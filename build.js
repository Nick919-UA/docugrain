const fs = require('fs');
const path = require('path');
const vm = require('vm');

const root = __dirname;
const templatePath = path.join(root, 'src', 'template.html');
const outPath = path.join(root, 'docugrain.html');

const workerPath = path.join(root, 'node_modules', 'pdfjs-dist', 'build', 'pdf.worker.min.js');
const pdfjsPath = path.join(root, 'node_modules', 'pdfjs-dist', 'build', 'pdf.min.js');
const pdflibPath = path.join(root, 'node_modules', 'pdf-lib', 'dist', 'pdf-lib.min.js');

const template = fs.readFileSync(templatePath, 'utf8');
const workerJs = fs.readFileSync(workerPath, 'utf8');
const pdfjsJs = fs.readFileSync(pdfjsPath, 'utf8');
const pdflibJs = fs.readFileSync(pdflibPath, 'utf8');

const safeInline = (code) => code.replace(/<\/script>/gi, '<\\/script>');

const inlineBundle = [
  '<!-- Embedded offline libraries: pdfjs-dist@3.11.174 + pdf-lib@1.17.1 -->',
  '<script>',
  safeInline(workerJs),
  '</script>',
  '<script>',
  safeInline(pdfjsJs),
  '</script>',
  '<script>',
  safeInline(pdflibJs),
  '</script>'
].join('\n');

if (!template.includes('<!-- __INLINE_LIBS__ -->')) {
  throw new Error('Placeholder <!-- __INLINE_LIBS__ --> not found in template.html');
}

const finalHtml = template.replace('<!-- __INLINE_LIBS__ -->', () => inlineBundle);
fs.writeFileSync(outPath, finalHtml, 'utf8');

const distWebDir = path.join(root, 'dist-web');
fs.mkdirSync(distWebDir, { recursive: true });
fs.writeFileSync(path.join(distWebDir, 'index.html'), finalHtml, 'utf8');

const sizeMB = (Buffer.byteLength(finalHtml, 'utf8') / (1024 * 1024)).toFixed(2);
console.log(`Built ${outPath} and dist-web/index.html (${sizeMB} MB)`);

// Self-check every inline script block and verify zero external network links
const scripts = [...finalHtml.matchAll(/<script>([\s\S]*?)<\/script>/g)].map((m) => m[1]);
if (scripts.length !== 4) {
  throw new Error(`Expected 4 inline script blocks, got ${scripts.length}`);
}
scripts.forEach((code, idx) => {
  new vm.Script(code, { filename: `inline-script-${idx}.js` });
});
const hasExternal = /<(?:script|link|img)[^>]+(?:src|href)=["']https?:/i.test(finalHtml);
if (hasExternal) {
  throw new Error('Detected external HTTP(S) asset reference in offline build!');
}
console.log(`Verified ${scripts.length} inline scripts (syntax OK) and 100% offline bundle.`);
