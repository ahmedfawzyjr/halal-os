const fs = require('fs');
const path = require('path');

const distDir = path.join(__dirname, 'dist');
if (!fs.existsSync(distDir)) {
  fs.mkdirSync(distDir, { recursive: true });
}

const filesToCopy = [
  'index.html',
  'index.css',
  'app.js',
  'quran.js',
  'start.html',
  'start.js',
  'system.js',
  'access.js',
  'cloud-crypto.js',
  'cloud.js',
  'amina.js',
  'study.js',
  'safa.js',
  'manifest.json',
  'favicon.svg',
  'sw.js'
];

filesToCopy.forEach(file => {
  const src = path.join(__dirname, file);
  const dest = path.join(distDir, file);
  if (fs.existsSync(src)) {
    fs.copyFileSync(src, dest);
    console.log(`[build-dist] Copied ${file} -> dist/${file}`);
  }
});

const dirsToCopy = ['locales', 'assets', 'mobile', 'player'];
dirsToCopy.forEach(dir => {
  const srcDir = path.join(__dirname, dir);
  const destDir = path.join(distDir, dir);
  if (fs.existsSync(srcDir)) {
    fs.cpSync(srcDir, destDir, { recursive: true });
    console.log(`[build-dist] Copied ${dir}/ -> dist/${dir}/`);
  }
});

// The Quran and hadith texts, with their terms
fs.cpSync(path.join(__dirname, 'islamic', 'data'), path.join(distDir, 'islamic', 'data'), { recursive: true });

// Copy Mosque Edition kiosk
const mosqueSrc = path.join(__dirname, 'editions', 'mosque');
const mosqueDest = path.join(distDir, 'editions', 'mosque');
if (fs.existsSync(mosqueSrc)) {
  fs.mkdirSync(path.dirname(mosqueDest), { recursive: true });
  fs.cpSync(mosqueSrc, mosqueDest, { recursive: true });
  console.log('[build-dist] Copied editions/mosque/ -> dist/editions/mosque/');
}

console.log('[build-dist] Static web distribution assets ready in dist/');
