// D10: src/ 에서 @tauri-apps/* import 는 src/ipc.ts·src/native.ts 안에서만 허용한다.
import { readdirSync, readFileSync } from 'node:fs';
import { join, relative, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
const srcDir = join(root, 'src');
const allowed = new Set(['src/ipc.ts', 'src/native.ts']);
// from '…' · import('…') · import '…' (side-effect)
const pattern = /(?:\bfrom\s*|\bimport\s*\(\s*|\bimport\s+)['"`]@tauri-apps\//;

const violations = [];
for (const entry of readdirSync(srcDir, { recursive: true })) {
  if (!entry.endsWith('.ts')) continue;
  const file = relative(root, join(srcDir, entry)).split(sep).join('/');
  if (allowed.has(file)) continue;
  readFileSync(join(srcDir, entry), 'utf8').split('\n').forEach((line, i) => {
    if (pattern.test(line)) violations.push(`${file}:${i + 1}: ${line.trim()}`);
  });
}

if (violations.length > 0) {
  console.error('check:imports: @tauri-apps import outside src/ipc.ts, src/native.ts');
  for (const v of violations) console.error(v);
  process.exit(1);
}
console.log('check:imports: ok');
