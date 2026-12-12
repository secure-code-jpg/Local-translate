import {readFile} from 'node:fs/promises';
import {Worker} from 'node:worker_threads';
import {once} from 'node:events';

function route(source, target) {
    if (!/^[a-z]{2}$/.test(source) || !/^[a-z]{2}$/.test(target) || source === target) {
        throw new Error('Invalid language pair');
    }
    return source === 'en' || target === 'en'
        ? [{from: source, to: target}]
        : [{from: source, to: 'en'}, {from: 'en', to: target}];
}

async function read_model(pair) {
    const root = new URL(`./${pair.from}-${pair.to}/`, import.meta.url);
    async function bytes(name) {
        // A dedicated backing store can move to the worker without copying a buffer pool.
        const data = await readFile(new URL(name, root), {
            buffer(size) {
                if (!Number.isSafeInteger(size) || size <= 0 || size > 128 * 1024 * 1024) {
                    throw new Error('Invalid model file size');
                }
                return new Uint8Array(size);
            },
        });
        if (data.byteLength !== data.buffer.byteLength) throw new Error('Incomplete model file');
        return data.buffer;
    }
    async function vocabularies() {
        try {
            return [await bytes('vocab')];
        } catch (error) {
            if (error.code !== 'ENOENT') throw error;
            return Promise.all([bytes('srcVocab'), bytes('trgVocab')]);
        }
    }
    const [model, shortlist, vocabs] = await Promise.all([
        bytes('model'), bytes('lexicalShortlist'), vocabularies(),
    ]);
    return {model, shortlist, vocabs};
}

async function run() {
    // Older helpers reject v2 as a language, so a stale installation fails closed.
    const [version, source, target] = process.argv.slice(2);
    if (version !== 'v2') throw new Error('Invalid protocol version');
    let models = route(source, target);
    let current = source + target;
    const worker = new Worker(new URL('./bergamot/worker/translator-worker.js', import.meta.url));
    const unexpected_exit = () => process.exit(1);
    worker.once('exit', unexpected_exit);

    // Bergamot 0.4.9's generic proxy clones every argument. Use the same worker
    // messages with a transfer list. Only one call is outstanding at a time.
    let serial = 0;
    async function call(name, args, transfers = []) {
        const id = ++serial;
        worker.postMessage({id, name, args}, transfers);
        const [reply] = await once(worker, 'message');
        if (reply.id !== id || reply.error) throw new Error('Bergamot worker failed');
        return reply.result;
    }

    const loaded = new Set();
    const ready = call('initialize', [{cacheSize: 0}]);
    async function ensure_model(pair) {
        const key = pair.from + pair.to;
        if (loaded.has(key)) return;
        if (loaded.size === 2) throw new Error('Too many models');
        const [buffers] = await Promise.all([read_model(pair), ready]);
        const transfers = [buffers.model, buffers.shortlist, ...buffers.vocabs];
        await call('loadTranslationModel', [pair, buffers], transfers);
        loaded.add(key);
    }
    try {
        for (const pair of models) await ensure_model(pair);

        // One request at a time: four ASCII language bytes, UTF-8 text, NUL.
        let frame = '';
        process.stdin.setEncoding('utf8');
        for await (const chunk of process.stdin) {
            frame += chunk;
            if (Buffer.byteLength(frame) > 4 + 2048 + 1) throw new Error('Oversized segment');
            if (!frame.endsWith('\0')) continue;
            const key = frame.slice(0, 4);
            const text = frame.slice(4, -1);
            if (!text || text.includes('\0')) throw new Error('Invalid segment');
            if (key !== current) {
                models = route(key.slice(0, 2), key.slice(2));
                for (const pair of models) await ensure_model(pair);
                current = key;
            }
            const texts = [{text, html: false, qualityScores: false}];
            const [result] = await call('translate', [{models, texts}]);
            const output = result.target.text;
            if (output.includes('\0') || Buffer.byteLength(output) > 32768) {
                throw new Error('Invalid translation');
            }
            process.stdout.write(output + '\0');
            frame = '';
        }
    } finally {
        worker.off('exit', unexpected_exit);
        await worker.terminate();
    }
}

run().catch(() => process.exit(1));
