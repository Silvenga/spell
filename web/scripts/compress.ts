import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { brotliCompressSync, constants, gzipSync, zstdCompressSync } from "node:zlib";

const files = readdirSync("dist", { recursive: true, withFileTypes: true });
for (const file of files) {
  if (!file.isFile() || /\.(zst|br|gz)$/.test(file.name)) {
    continue;
  }

  const path = join(file.parentPath, file.name);
  const bytes = readFileSync(path);
  const zstd = zstdCompressSync(bytes, { params: { [constants.ZSTD_c_compressionLevel]: 9 } });
  const brotli = brotliCompressSync(bytes, { params: { [constants.BROTLI_PARAM_QUALITY]: 6 } });
  writeFileSync(`${path}.zst`, zstd);
  writeFileSync(`${path}.br`, brotli);
  writeFileSync(`${path}.gz`, gzipSync(bytes, { level: 6 }));
}
