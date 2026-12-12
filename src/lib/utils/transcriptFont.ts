import "@/styles/transcriptFont.css";
import localFont from "virtual:bolai-transcript-font";
import { invoke } from "@tauri-apps/api/core";

function addFont(source: string | ArrayBuffer) {
  const face = new FontFace("BOL AI Nastaleeq", source, {
    display: "swap",
    unicodeRange: "U+0600-06FF,U+0750-077F,U+0870-08FF,U+FB50-FDFF,U+FE70-FEFF",
  });
  document.fonts.add(face);
}

if (localFont) {
  addFont(`url(${JSON.stringify(localFont)})`);
} else {
  addFont('local("Jameel Noori Nastaleeq")');
  void invoke<ArrayBuffer>("read_local_urdu_font")
    .then(async (bytes) => {
      if (bytes.byteLength === 0) return;
      const font = new FontFace("BOL AI local Urdu", bytes, {
        display: "swap",
        unicodeRange:
          "U+0600-06FF,U+0750-077F,U+0870-08FF,U+FB50-FDFF,U+FE70-FEFF",
      });
      document.fonts.add(await font.load());
    })
    .catch(() => {
      // A local font is optional. The system fallback remains available.
    });
}
