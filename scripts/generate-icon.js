/**
 * Generates crisp 256x256 PNG and multi-entry Windows ICO icons in build/
 * with zero external dependencies (pure Node.js + zlib).
 */
const fs = require('fs');
const path = require('path');
const zlib = require('zlib');

const iconsDir = path.join(__dirname, '..', 'src-tauri', 'icons');
fs.mkdirSync(iconsDir, { recursive: true });

function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) {
    c ^= buf[i];
    for (let k = 0; k < 8; k++) {
      c = (c >>> 1) ^ (0xedb88320 & -(c & 1));
    }
  }
  return (c ^ 0xffffffff) >>> 0;
}

function pngChunk(type, data) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length, 0);
  const typeBuf = Buffer.from(type, 'ascii');
  const crcBuf = Buffer.alloc(4);
  crcBuf.writeUInt32BE(crc32(Buffer.concat([typeBuf, data])), 0);
  return Buffer.concat([len, typeBuf, data, crcBuf]);
}

function encodePng(width, height, rgba) {
  const sig = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8; // bit depth
  ihdr[9] = 6; // RGBA
  ihdr[10] = 0;
  ihdr[11] = 0;
  ihdr[12] = 0;

  const stride = width * 4;
  const raw = Buffer.alloc((stride + 1) * height);
  for (let y = 0; y < height; y++) {
    raw[y * (stride + 1)] = 0; // filter none
    rgba.copy(raw, y * (stride + 1) + 1, y * stride, (y + 1) * stride);
  }
  const compressed = zlib.deflateSync(raw, { level: 9 });
  return Buffer.concat([
    sig,
    pngChunk('IHDR', ihdr),
    pngChunk('IDAT', compressed),
    pngChunk('IEND', Buffer.alloc(0))
  ]);
}

function clamp(v, min, max) {
  return v < min ? min : v > max ? max : v;
}

function smoothstep(edge0, edge1, x) {
  const t = clamp((x - edge0) / (edge1 - edge0), 0, 1);
  return t * t * (3 - 2 * t);
}

function blendPixel(buf, idx, r, g, b, a) {
  if (a <= 0) return;
  const sa = clamp(a, 0, 1);
  const da = buf[idx + 3] / 255;
  const outA = sa + da * (1 - sa);
  if (outA <= 0) return;
  buf[idx] = Math.round((r * sa + buf[idx] * da * (1 - sa)) / outA);
  buf[idx + 1] = Math.round((g * sa + buf[idx + 1] * da * (1 - sa)) / outA);
  buf[idx + 2] = Math.round((b * sa + buf[idx + 2] * da * (1 - sa)) / outA);
  buf[idx + 3] = Math.round(outA * 255);
}

function sdRoundedBox(px, py, bx, by, r) {
  const qx = Math.abs(px) - bx + r;
  const qy = Math.abs(py) - by + r;
  return Math.hypot(Math.max(qx, 0), Math.max(qy, 0)) + Math.min(Math.max(qx, qy), 0) - r;
}

function renderIcon(size) {
  const buf = Buffer.alloc(size * size * 4);
  const s = size;
  const half = s / 2;

  // Tilt angle for scanned document sheet (-4.5 deg)
  const angle = (-4.5 * Math.PI) / 180;
  const cosA = Math.cos(angle);
  const sinA = Math.sin(angle);

  for (let y = 0; y < s; y++) {
    for (let x = 0; x < s; x++) {
      const idx = (y * s + x) * 4;
      const nx = (x + 0.5 - half) / half; // -1..1
      const ny = (y + 0.5 - half) / half;

      // 1. Rounded app badge background
      const bgDist = sdRoundedBox(nx, ny, 0.90, 0.90, 0.24);
      const bgAlpha = 1 - smoothstep(-0.012, 0.012, bgDist);
      if (bgAlpha > 0) {
        const grad = clamp((nx * 0.35 + ny * 0.65 + 1) * 0.5, 0, 1);
        const r = 24 + grad * 14;
        const g = 58 + grad * 48;
        const b = 158 + grad * 72;
        blendPixel(buf, idx, r, g, b, bgAlpha);

        // Subtle inner highlight border
        const rim = smoothstep(-0.04, -0.01, bgDist) * (1 - smoothstep(-0.005, 0.01, bgDist));
        blendPixel(buf, idx, 147, 197, 253, rim * 0.28);
      }

      // 2. Tilted paper sheet drop shadow
      const sx = nx - 0.025;
      const sy = ny - 0.035;
      const rsx = sx * cosA - sy * sinA;
      const rsy = sx * sinA + sy * cosA;
      const shadowDist = sdRoundedBox(rsx, rsy, 0.45, 0.57, 0.055);
      const shadowAlpha = (1 - smoothstep(-0.03, 0.10, shadowDist)) * bgAlpha * 0.38;
      blendPixel(buf, idx, 8, 16, 40, shadowAlpha);

      // 3. Tilted paper sheet
      const rx = nx * cosA - ny * sinA;
      const ry = nx * sinA + ny * cosA;
      const docDist = sdRoundedBox(rx, ry, 0.44, 0.56, 0.05);
      const docAlpha = (1 - smoothstep(-0.01, 0.01, docDist)) * bgAlpha;
      if (docAlpha > 0) {
        // Warm paper gradient from top (scanned) to bottom
        const paperR = ny < 0.02 ? 250 : 244;
        const paperG = ny < 0.02 ? 249 : 246;
        const paperB = ny < 0.02 ? 244 : 252;
        blendPixel(buf, idx, paperR, paperG, paperB, docAlpha);

        // Document text lines (in rotated paper coords)
        const lines = [
          { y: -0.34, x0: -0.29, x1: 0.14, h: 0.042, col: [30, 41, 59] },
          { y: -0.21, x0: -0.29, x1: 0.28, h: 0.026, col: [100, 116, 139] },
          { y: -0.11, x0: -0.29, x1: 0.24, h: 0.026, col: [100, 116, 139] },
          { y: 0.12,  x0: -0.29, x1: 0.28, h: 0.026, col: [100, 116, 139] },
          { y: 0.22,  x0: -0.29, x1: 0.18, h: 0.026, col: [100, 116, 139] },
          { y: 0.34,  x0: -0.29, x1: 0.06, h: 0.026, col: [148, 163, 184] }
        ];
        for (const ln of lines) {
          const cx = (ln.x0 + ln.x1) / 2;
          const bw = (ln.x1 - ln.x0) / 2;
          const ld = sdRoundedBox(rx - cx, ry - ln.y, bw, ln.h, ln.h * 0.8);
          const la = (1 - smoothstep(-0.008, 0.008, ld)) * docAlpha;
          blendPixel(buf, idx, ln.col[0], ln.col[1], ln.col[2], la);
        }

        // Small blue stamp circle at bottom-right of paper
        const stampD = Math.abs(Math.hypot(rx - 0.19, ry - 0.34) - 0.095) - 0.016;
        const stampA = (1 - smoothstep(-0.008, 0.008, stampD)) * docAlpha * 0.85;
        blendPixel(buf, idx, 37, 99, 235, stampA);
      }

      // 4. Horizontal scanner laser beam + soft cyan glow across the icon
      const beamY = 0.01;
      const inBeamX = 1 - smoothstep(0.68, 0.74, Math.abs(nx));
      const glow = Math.exp(-Math.pow((ny - beamY) / 0.11, 2)) * inBeamX * bgAlpha;
      blendPixel(buf, idx, 56, 189, 248, glow * 0.55);

      const coreDist = sdRoundedBox(nx, ny - beamY, 0.68, 0.026, 0.026);
      const coreAlpha = (1 - smoothstep(-0.008, 0.008, coreDist)) * bgAlpha;
      blendPixel(buf, idx, 125, 211, 252, coreAlpha);

      const whiteCoreDist = sdRoundedBox(nx, ny - beamY, 0.64, 0.012, 0.012);
      const whiteCoreAlpha = (1 - smoothstep(-0.006, 0.006, whiteCoreDist)) * bgAlpha;
      blendPixel(buf, idx, 255, 255, 255, whiteCoreAlpha * 0.95);
    }
  }

  return encodePng(size, size, buf);
}

function buildIco(pngBuffers) {
  const count = pngBuffers.length;
  const header = Buffer.alloc(6);
  header.writeUInt16LE(0, 0); // reserved
  header.writeUInt16LE(1, 2); // ICO type
  header.writeUInt16LE(count, 4);

  const dirEntries = [];
  let offset = 6 + count * 16;

  for (const { size, buf } of pngBuffers) {
    const entry = Buffer.alloc(16);
    entry[0] = size >= 256 ? 0 : size;
    entry[1] = size >= 256 ? 0 : size;
    entry[2] = 0; // palette
    entry[3] = 0; // reserved
    entry.writeUInt16LE(1, 4); // planes
    entry.writeUInt16LE(32, 6); // bpp
    entry.writeUInt32LE(buf.length, 8);
    entry.writeUInt32LE(offset, 12);
    dirEntries.push(entry);
    offset += buf.length;
  }

  return Buffer.concat([header, ...dirEntries, ...pngBuffers.map((p) => p.buf)]);
}

const png256 = renderIcon(256);
const png128 = renderIcon(128);
const png64 = renderIcon(64);
const png48 = renderIcon(48);
const png32 = renderIcon(32);
const png16 = renderIcon(16);

fs.writeFileSync(path.join(iconsDir, 'icon.png'), png256);
fs.writeFileSync(path.join(iconsDir, '128x128.png'), png128);
fs.writeFileSync(path.join(iconsDir, '32x32.png'), png32);

const ico = buildIco([
  { size: 256, buf: png256 },
  { size: 128, buf: png128 },
  { size: 64, buf: png64 },
  { size: 48, buf: png48 },
  { size: 32, buf: png32 },
  { size: 16, buf: png16 }
]);
fs.writeFileSync(path.join(iconsDir, 'icon.ico'), ico);

console.log('Generated Tauri icons in src-tauri/icons/');
