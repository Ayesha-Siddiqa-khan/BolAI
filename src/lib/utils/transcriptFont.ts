import "@/styles/transcriptFont.css";
import localFont from "virtual:bolai-transcript-font";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

function fontFace(family: string, source: string | ArrayBuffer) {
  return new FontFace(family, source, {
    display: "swap",
    unicodeRange: "U+0600-06FF,U+0750-077F,U+0870-08FF,U+FB50-FDFF,U+FE70-FEFF",
  });
}

document.fonts.add(
  fontFace(
    "BOL AI Nastaleeq",
    localFont
      ? `url(${JSON.stringify(localFont)})`
      : 'local("Jameel Noori Nastaleeq")',
  ),
);

let installedFace: FontFace | undefined;
let loadVersion = 0;

function showLocalFont(face: FontFace) {
  if (installedFace) document.fonts.delete(installedFace);
  document.fonts.add(face);
  installedFace = face;
}

async function refreshLocalFont() {
  const version = ++loadVersion;
  try {
    const bytes = await invoke<ArrayBuffer>("read_local_urdu_font");
    if (!bytes.byteLength) return;
    const face = await fontFace("BOL AI local Urdu", bytes).load();
    if (version === loadVersion) showLocalFont(face);
  } catch {
    // The system or private-build font remains available.
  }
}

void listen("local-urdu-font-changed", refreshLocalFont).catch(() => {});
void refreshLocalFont();

export async function installLocalUrduFont(file: File) {
  if (file.size > 16 * 1024 * 1024) throw new Error("Font is too large");
  const bytes = await file.arrayBuffer();
  const face = await fontFace("BOL AI local Urdu", bytes).load();
  await invoke("install_local_urdu_font", bytes);
  ++loadVersion;
  showLocalFont(face);
}
