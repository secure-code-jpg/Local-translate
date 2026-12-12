import {readFile} from 'node:fs/promises';
import {TranslatorBacking} from './bergamot/translator.js';

const [source, target] = process.argv.slice(2);
if (![source, target].every(code => /^[a-z]{2}$/.test(code)) || source === target) {
    throw new Error('Invalid language pair');
}

const models = source === 'en' || target === 'en'
    ? [{from: source, to: target}]
    : [{from: source, to: 'en'}, {from: 'en', to: target}];

async function load_model(engine, pair) {
    const root = new URL(`./${pair.from}-${pair.to}/`, import.meta.url);
    async function bytes(name) {
        const data = await readFile(new URL(name, root));
        return data.buffer.slice(data.byteOffset, data.byteOffset + data.byteLength);
    }
    const model = await bytes('model');
    const shortlist = await bytes('lexicalShortlist');
    let vocabs;
    try {
        vocabs = [await bytes('vocab')];
    } catch (error) {
        if (error.code !== 'ENOENT') throw error;
        vocabs = [await bytes('srcVocab'), await bytes('trgVocab')];
    }
    await engine.loadTranslationModel(pair, {model, shortlist, vocabs});
}

async function run() {
    const backing = new TranslatorBacking({cacheSize: 0, registryUrl: 'data:application/json,{}'});
    const {worker, exports: engine} = await backing.loadWorker();
    try {
        for (const pair of models) await load_model(engine, pair);
        // Rust submits one bounded segment at a time. NUL is reserved for framing.
        let text = '';
        process.stdin.setEncoding('utf8');
        for await (const chunk of process.stdin) {
            text += chunk;
            if (Buffer.byteLength(text) > 2049) throw new Error('Oversized segment');
            if (!text.endsWith('\0')) continue;
            const texts = [{text: text.slice(0, -1), html: false, qualityScores: false}];
            const [result] = await engine.translate({models, texts});
            const output = result.target.text;
            if (output.includes('\0') || Buffer.byteLength(output) > 32768) {
                throw new Error('Invalid translation');
            }
            process.stdout.write(output + '\0');
            text = '';
        }
    } finally {
        worker.terminate();
    }
}

run().catch(() => process.exit(1));
