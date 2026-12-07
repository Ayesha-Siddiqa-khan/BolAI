import React, { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { listen } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";
import { create } from "zustand";
import { commands } from "@/bindings";
import { Button } from "@/components/ui/Button";
import { useModelStore } from "@/stores/modelStore";

interface Update {
  text: string | null;
  error: string | null;
  pending: number;
  done: boolean;
}

interface PageState {
  text: string;
  listening: boolean;
  readingFile: boolean;
  pending: number;
  error: string | null;
  typeIntoApps: boolean;
  file: string | null;
}

/** Kept outside the page, so text keeps arriving while another page is open. */
const useComputerAudio = create<PageState>(() => ({
  text: "",
  listening: false,
  readingFile: false,
  pending: 0,
  error: null,
  typeIntoApps: false,
  file: null,
}));
const set = useComputerAudio.setState;

let subscribed = false;
const subscribe = () => {
  if (subscribed) return;
  subscribed = true;
  void listen<Update>("computer-audio", ({ payload }) => {
    set((s) => ({
      text: payload.text
        ? `${s.text}${s.text && !s.text.endsWith("\n") ? " " : ""}${payload.text}`
        : s.text,
      pending: payload.pending,
      error: payload.error ?? s.error,
      listening: payload.done ? false : s.listening,
    }));
  });
  // The window may have been reloaded while capture was running.
  void commands
    .isComputerAudioRunning()
    .then((listening) => set({ listening }));
};

const start = async () => {
  const { typeIntoApps, file } = useComputerAudio.getState();
  set({ error: null, listening: true });
  const result = await commands.startComputerAudio(typeIntoApps, file);
  if (result.status !== "ok") set({ error: result.error, listening: false });
};

const stop = async () => {
  await commands.stopComputerAudio();
  set({ listening: false });
};

const transcribeFile = async () => {
  const picked = await open({ multiple: false, directory: false });
  if (typeof picked !== "string") return;
  set({ error: null, readingFile: true, pending: 0 });
  const result = await commands.transcribeMediaFile(picked);
  set((s) => ({
    readingFile: false,
    pending: 0,
    error: result.status === "ok" ? s.error : result.error,
  }));
};

const chooseTextFile = async () => {
  const path = await save({
    filters: [{ name: "Text", extensions: ["txt"] }],
    defaultPath: "transcript.txt",
  });
  if (path) set({ file: path });
};

/** Transcribe a video, call or file into one text box. */
export const ComputerAudio: React.FC = () => {
  const { t } = useTranslation();
  const s = useComputerAudio();
  const box = useRef<HTMLTextAreaElement>(null);
  const busy = s.listening || s.readingFile;
  const model = useModelStore(
    (m) => m.models.find((x) => x.id === m.currentModel)?.name,
  );

  useEffect(subscribe, []);
  // Follow new text while it is arriving.
  useEffect(() => {
    if (busy && box.current) box.current.scrollTop = box.current.scrollHeight;
  }, [s.text, busy]);

  const saveAs = async () => {
    const path = await save({
      filters: [{ name: "Text", extensions: ["txt"] }],
      defaultPath: "transcript.txt",
    });
    if (!path) return;
    const result = await commands.saveTextFile(path, s.text);
    if (result.status !== "ok") set({ error: result.error });
  };

  return (
    <div className="mx-auto w-full max-w-3xl space-y-4 px-[12px]">
      <h1 className="text-xl font-semibold">{t("computerAudio.title")}</h1>
      <p className="text-sm text-ink-3">{t("computerAudio.description")}</p>

      {model && (
        <p className="text-sm">{t("computerAudio.model", { name: model })}</p>
      )}

      <div className="flex flex-wrap gap-2">
        {s.listening ? (
          <Button variant="danger" onClick={stop}>
            {t("computerAudio.stop")}
          </Button>
        ) : (
          <Button onClick={start} disabled={s.readingFile}>
            {t("computerAudio.start")}
          </Button>
        )}
        <Button variant="secondary" onClick={transcribeFile} disabled={busy}>
          {t("computerAudio.chooseFile")}
        </Button>
      </div>

      <div className="space-y-2 text-sm">
        <label className="flex items-start gap-2">
          <input
            type="checkbox"
            className="mt-1"
            checked={s.typeIntoApps}
            disabled={s.listening}
            onChange={(e) => set({ typeIntoApps: e.target.checked })}
          />
          <span>{t("computerAudio.typeIntoApps")}</span>
        </label>
        <div className="flex flex-wrap items-center gap-2">
          <Button
            variant="secondary"
            size="sm"
            onClick={chooseTextFile}
            disabled={s.listening}
          >
            {t("computerAudio.writeToFile")}
          </Button>
          {s.file && (
            <>
              <span className="min-w-0 break-all text-ink-3" dir="ltr">
                {s.file}
              </span>
              <Button
                variant="secondary"
                size="sm"
                onClick={() => set({ file: null })}
                disabled={s.listening}
              >
                {t("computerAudio.noFile")}
              </Button>
            </>
          )}
        </div>
      </div>

      <p className="text-sm text-ink-3" role="status">
        {s.readingFile
          ? t("computerAudio.readingFile", { count: s.pending })
          : s.listening
            ? t("computerAudio.listening", { count: s.pending })
            : s.pending > 0
              ? t("computerAudio.finishing", { count: s.pending })
              : null}
      </p>
      {s.error && <p className="text-sm text-red-500">{s.error}</p>}

      <textarea
        ref={box}
        dir="auto"
        rows={14}
        value={s.text}
        onChange={(e) => set({ text: e.target.value })}
        placeholder={t("computerAudio.placeholder")}
        aria-label={t("computerAudio.title")}
        className="w-full resize-y rounded-lg border border-line bg-transparent p-3 text-base leading-relaxed focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary"
      />

      <div className="flex flex-wrap gap-2">
        <Button
          variant="secondary"
          size="sm"
          disabled={!s.text}
          onClick={() => navigator.clipboard.writeText(s.text)}
        >
          {t("computerAudio.copy")}
        </Button>
        <Button
          variant="secondary"
          size="sm"
          disabled={!s.text}
          onClick={saveAs}
        >
          {t("computerAudio.save")}
        </Button>
        <Button
          variant="secondary"
          size="sm"
          disabled={!s.text}
          onClick={() => set({ text: "" })}
        >
          {t("computerAudio.clear")}
        </Button>
      </div>
    </div>
  );
};
