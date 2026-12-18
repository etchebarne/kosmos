/** The pictures a conversation shows: the raster kinds every client draws, told by how their bytes begin. */
const SIGNATURES: readonly { readonly mediaType: string; readonly extension: string; readonly matches: (bytes: Uint8Array) => boolean }[] = [
  { mediaType: "image/png", extension: ".png", matches: (bytes) => startsWith(bytes, [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]) },
  { mediaType: "image/jpeg", extension: ".jpg", matches: (bytes) => startsWith(bytes, [0xff, 0xd8, 0xff]) },
  { mediaType: "image/gif", extension: ".gif", matches: (bytes) => startsWith(bytes, ascii("GIF87a")) || startsWith(bytes, ascii("GIF89a")) },
  { mediaType: "image/webp", extension: ".webp", matches: (bytes) => startsWith(bytes, ascii("RIFF")) && startsWith(bytes.subarray(8), ascii("WEBP")) },
  { mediaType: "image/bmp", extension: ".bmp", matches: (bytes) => startsWith(bytes, ascii("BM")) && bytes.length > 26 },
];

export interface ImageType {
  readonly mediaType: string;
  /** With its dot. */
  readonly extension: string;
}

/** What kind of picture the bytes are; null when they aren't one, whatever their file is called. */
export function imageType(bytes: Uint8Array): ImageType | null {
  const found = SIGNATURES.find((signature) => signature.matches(bytes));
  return found ? { mediaType: found.mediaType, extension: found.extension } : null;
}

function ascii(text: string): number[] {
  return [...text].map((character) => character.charCodeAt(0));
}

function startsWith(bytes: Uint8Array, prefix: readonly number[]): boolean {
  return bytes.length >= prefix.length && prefix.every((byte, index) => bytes[index] === byte);
}
