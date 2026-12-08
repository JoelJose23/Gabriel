// Temporary probe: executes the real frontend API module (src/api/index.ts)
// against a live engine — the exact code path the "Install Models" button uses.
import { getModelCatalogue, installModel, listModels } from '../src/api/index.ts';

const catalogue = await getModelCatalogue();
console.log(`catalogue: ${catalogue.data.length} entries`);
for (const e of catalogue.data) {
  console.log(`  ${e.id.padEnd(32)} ${e.kind.padEnd(6)} installed=${e.installed}`);
}

const target = 'qwen2.5-0.5b-instruct';
console.log(`\ninstalling ${target} (already cached) through the frontend client...`);
const status = await installModel(target);
console.log('install returned:', JSON.stringify(status));

const models = await listModels();
console.log('\nmodels now resident:');
for (const m of models.data) console.log(`  ${m.id.padEnd(32)} ${m.residency}`);