import {readFile} from 'node:fs/promises';
import {TranslatorBacking} from './bergamot/translator.js';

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
        const data = await readFile(new URL(name, root));
        if (data.byteOffset === 0 && data.byteLength === data.buffer.byteLength) {
            return data.buffer;
        }
        return data.buffer.slice(data.byteOffset, data.byteOffset + data.byteLength);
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

async function start_worker(pair) {
    const backing = new TranslatorBacking({cacheSize: 0, registryUrl: 'data:application/json,{}'});
    const [instance, buffers] = await Promise.all([backing.loadWorker(), read_model(pair)]);
    await instance.exports.loadTranslationModel(pair, buffers);
    return instance;
}

async function run() {
    // Older helpers reject v2 as a language, so a stale installation fails closed.
    const [version, source, target] = process.argv.slice(2);
    if (version !== 'v2') throw new Error('Invalid protocol version');
    let models = route(source, target);
    let current = source + target;
    const {worker, exports: engine} = await start_worker(models[0]);
    const loaded = new Set([models[0].from + models[0].to]);
    async function ensure_model(pair) {
        const key = pair.from + pair.to;
        if (loaded.has(key)) return;
        if (loaded.size === 2) throw new Error('Too many models');
        await engine.loadTranslationModel(pair, await read_model(pair));
        loaded.add(key);
    }
    try {
        if (models.length === 2) await ensure_model(models[1]);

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
            const [result] = await engine.translate({models, texts});
            const output = result.target.text;
            if (output.includes('\0') || Buffer.byteLength(output) > 32768) {
                throw new Error('Invalid translation');
            }
            process.stdout.write(output + '\0');
            frame = '';
        }
    } finally {
        worker.terminate();
    }
}

run().catch(() => process.exit(1));
