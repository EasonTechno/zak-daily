import { execFileSync } from 'node:child_process';
import { createWriteStream, readdirSync, readlinkSync } from 'node:fs';
import { access, mkdir, rename, rm } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { pipeline } from 'node:stream/promises';
import { packager } from '@electron/packager';
import checksums from 'electron/checksums.json' with { type: 'json' };
import yazl from 'yazl';
import pkg from '../package.json' with { type: 'json' };

const root = resolve(import.meta.dirname, '..');
const dist = join(root, 'dist');
const { productName, version } = pkg;
const target = process.argv[2] ?? 'all';
if (!['all', 'mac', 'win'].includes(target)) throw new Error('Expected all, mac or win.');

// Keep Chinese and the English fallback, including Chromium's gender variants.
async function trimLocales({ buildPath, platform }) {
  const contents = join(buildPath, 'Electron.app', 'Contents');
  const directories = platform === 'win32'
    ? [join(buildPath, 'locales')]
    : [join(contents, 'Resources'),
       join(contents, 'Frameworks', 'Electron Framework.framework', 'Versions', 'A', 'Resources')];
  for (const directory of directories) {
    for (const name of readdirSync(directory)) {
      if (!name.endsWith(platform === 'win32' ? '.pak' : '.lproj')) continue;
      if (/^(en-US|zh-CN|zh-TW)\.pak$/.test(name)) continue;
      if (/^(en|zh_CN|zh_TW)(?:_(?:FEMININE|MASCULINE|NEUTER))?\.lproj$/.test(name)) continue;
      await rm(join(directory, name), { recursive: true });
    }
  }
}

// Extracted Mac apps depend on relative framework links and Unix executable bits.
function addTree(zip, directory, prefix) {
  for (const entry of readdirSync(directory, { withFileTypes: true })) {
    const source = join(directory, entry.name);
    const name = prefix + '/' + entry.name;
    if (entry.isSymbolicLink()) {
      zip.addBuffer(Buffer.from(readlinkSync(source)), name, { mode: 0o120777, compress: false });
    } else if (entry.isDirectory()) {
      zip.addEmptyDirectory(name);
      addTree(zip, source, name);
    } else if (entry.isFile()) {
      zip.addFile(source, name);
    }
  }
}

async function archive(directory, prefix, file) {
  const zip = new yazl.ZipFile();
  zip.on('error', error => zip.outputStream.destroy(error));
  addTree(zip, directory, prefix);
  zip.end();
  await pipeline(zip.outputStream, createWriteStream(file + '.tmp'));
  await rename(file + '.tmp', file);
  console.log('Wrote', file);
}

// This is local ad-hoc signing only. It does not confer a publisher identity.
function signMac(app) {
  if (process.platform === 'darwin') {
    execFileSync('codesign', ['--force', '--deep', '--sign', '-', app], { stdio: 'inherit' });
    execFileSync('codesign', ['--verify', '--strict', '--deep', app], { stdio: 'inherit' });
  } else {
    execFileSync('rcodesign', ['sign', app], { stdio: 'inherit' });
  }
}

async function build(platform, arch, label) {
  const mac = platform === 'darwin';
  const [folder] = await packager({
    dir: root,
    name: productName,
    out: dist,
    tmpdir: dist,
    appVersion: version,
    appBundleId: 'com.zakdaily.desktop',
    appCategoryType: 'public.app-category.productivity',
    icon: join(root, 'build', mac ? 'icon.icns' : 'icon.ico'),
    win32metadata: { CompanyName: productName },
    electronVersion: pkg.devDependencies.electron,
    download: { checksums, cacheRoot: join(dist, 'cache'), tempDirectory: dist },
    afterExtract: [trimLocales],
    platform, arch, overwrite: true, asar: true, prune: false,
    // No runtime dependencies. Keep tests, packaging tools and user files out.
    ignore: file => !!file && (
      !/^\/(?:package\.json$|(?:desktop|web)(?:\/|$))/.test(file) ||
      /\/(?:\.|tests?\/|tests?$)|\.(?:test|spec)\./.test(file)
    )
  });
  if (!folder) throw new Error('No output for ' + label);
  const file = join(dist, `Zak-Daily-${version}-${label}.zip`);
  if (mac) {
    const name = productName + '.app';
    const app = join(folder, name);
    const resources = join(app, 'Contents', 'Resources');
    for (const license of ['LICENSE', 'LICENSES.chromium.html']) {
      await rename(join(folder, license), join(resources, license));
    }
    signMac(app);
    await archive(app, name, file);
  } else {
    await archive(folder, productName, file);
  }
}

await mkdir(dist, { recursive: true });
await access(join(root, pkg.main));
await access(join(root, 'web', 'index.html'));
if (target !== 'mac') await build('win32', 'x64', 'Windows-x64');
if (target !== 'win') {
  await build('darwin', 'arm64', 'macOS-arm64');
  await build('darwin', 'x64', 'macOS-x64');
}
