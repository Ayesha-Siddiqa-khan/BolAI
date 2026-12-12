import React, { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { listen } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";
import { platform } from "@tauri-apps/plugin-os";
import { create } from "zustand";
import { persist } from "zustand/middleware";
import {
  commands,
  type ComputerAudioOutputMode,
  type ComputerAudioStatus,
} from "@/bindings";
import { Button } from "@/components/ui/Button";
import { useSettings } from "@/hooks/useSettings";
import { useModelStore } from "@/stores/modelStore";
import { getTextDirection } from "@/lib/utils/rtl";
import i18n from "@/i18n";
import { installLocalUrduFont } from "@/lib/utils/transcriptFont";
import { TranslationModels } from "./TranslationModels";

interface Update {
  text: string | null;
  translation: string | null;
  error: string | null;
  no_playback?: boolean;
  pending: number;
  done: boolean;
  recording: boolean;
  model_load?: ModelLoadTiming;
  typing_target?: TypingTargetStatus;
}

type TypingTargetStatus = "waiting" | "locked" | "unavailable";

interface ModelLoadTiming {
  model_id: string;
  model_name: string;
  elapsed_ms: number;
}

interface PageState {
  text: string;
  status: ComputerAudioStatus;
  preparingSince: number | null;
  modelLoadTimes: Record<string, ModelLoadTiming>;
  readingFile: boolean;
  pending: number;
  error: string | null;
  typeIntoApps: boolean;
  lockTypingTarget: boolean;
  typingTargetStatus: TypingTargetStatus | null;
  file: string | null;
}

/**
 * Kept outside the page, so text keeps arriving while another page is open.
 * Where the text goes is also remembered across restarts, until changed here.
 */
const useComputerAudio = create<PageState>()(
  persist(
    (): PageState => ({
      text: "",
      status: "idle",
      preparingSince: null,
      modelLoadTimes: {},
      readingFile: false,
      pending: 0,
      error: null,
      typeIntoApps: true,
      lockTypingTarget: false,
      typingTargetStatus: null,
      file: null,
    }),
    {
      name: "bolai.computerAudio",
      partialize: ({
        typeIntoApps,
        lockTypingTarget,
        file,
        modelLoadTimes,
      }) => ({
        typeIntoApps,
        lockTypingTarget,
        file,
        modelLoadTimes,
      }),
    },
  ),
);
const set = useComputerAudio.setState;

let subscribed = false;
let request = 0;
const syncStatus = async () => {
  const current = request;
  const status = await commands.isComputerAudioRunning();
  if (current === request) {
    set((s) => ({
      status,
      preparingSince:
        status === "preparing" ? (s.preparingSince ?? performance.now()) : null,
    }));
  }
};

const subscribe = () => {
  if (subscribed) return;
  subscribed = true;
  void listen<Update>("computer-audio", ({ payload }) => {
    if (payload.typing_target) {
      set({ typingTargetStatus: payload.typing_target });
      return;
    }
    const timing = payload.model_load;
    if (timing) {
      set((s) => ({
        modelLoadTimes: { ...s.modelLoadTimes, [timing.model_id]: timing },
      }));
      return;
    }
    set((s) => ({
      text: payload.text
        ? `${s.text}${s.text && !s.text.endsWith("\n") ? " " : ""}${payload.text}`
        : s.text,
      pending: payload.pending,
      error:
        payload.error ??
        s.error ??
        (payload.no_playback ? i18n.t("computerAudio.noPlayback") : null),
    }));
    if (payload.done || payload.recording) void syncStatus();
  }).then(syncStatus);
};

const start = async () => {
  const { typeIntoApps, file, lockTypingTarget } = useComputerAudio.getState();
  const lockTarget =
    platform() === "windows" && typeIntoApps && lockTypingTarget;
  const current = ++request;
  set({
    error: null,
    status: "preparing",
    preparingSince: performance.now(),
    typingTargetStatus: null,
  });
  const result = await commands.startComputerAudio(
    typeIntoApps,
    file,
    lockTarget,
  );
  if (current !== request) return;
  if (result.status === "ok") await syncStatus();
  else set({ error: result.error, status: "idle", preparingSince: null });
};

const stop = async () => {
  ++request;
  await commands.stopComputerAudio();
  set({ status: "idle", preparingSince: null });
};

const transcribeFile = async () => {
  const picked = await open({ multiple: false, directory: false });
  if (typeof picked !== "string") return;
  const { typeIntoApps, file, lockTypingTarget } = useComputerAudio.getState();
  const lockTarget =
    platform() === "windows" && typeIntoApps && lockTypingTarget;
  set({ error: null, readingFile: true, pending: 0, typingTargetStatus: null });
  const result = await commands.transcribeMediaFile(
    picked,
    typeIntoApps,
    file,
    lockTarget,
  );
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

function LoadingTime({
  since,
  format,
}: {
  since: number;
  format: Intl.NumberFormat;
}) {
  const [elapsed, setElapsed] = useState(() => performance.now() - since);
  useEffect(() => {
    const timer = window.setInterval(
      () => setElapsed(performance.now() - since),
      250,
    );
    return () => window.clearInterval(timer);
  }, [since]);
  return (
    <span aria-hidden="true" className="tabular-nums">
      {" · "}
      {format.format(Math.floor(elapsed / 1000))}
    </span>
  );
}

/** Transcribe a video, call or file into one text box. */
export const ComputerAudio: React.FC = () => {
  const { t, i18n } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  const s = useComputerAudio();
  const box = useRef<HTMLTextAreaElement>(null);
  const fontInput = useRef<HTMLInputElement>(null);
  const [fontStatus, setFontStatus] = useState<"loading" | "ready" | "error">();
  const capturing = s.status !== "idle";
  const busy = capturing || s.readingFile;
  const outputMode = getSetting("computer_audio_output_mode") ?? "original";
  const model = useModelStore((m) =>
    m.models.find((x) => x.id === m.currentModel),
  );
  const timings = Object.values(s.modelLoadTimes);
  const selectedTiming = model && s.modelLoadTimes[model.id];
  const seconds = new Intl.NumberFormat(i18n.language, {
    style: "unit",
    unit: "second",
    unitDisplay: "short",
    maximumFractionDigits: 1,
  });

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

      <div className="flex flex-wrap items-center gap-2 text-sm">
        <label htmlFor="computer-audio-output">
          {t("computerAudio.outputMode")}
        </label>
        <select
          id="computer-audio-output"
          value={outputMode}
          disabled={busy || isUpdating("computer_audio_output_mode")}
          onChange={(e) =>
            void updateSetting(
              "computer_audio_output_mode",
              e.target.value as ComputerAudioOutputMode,
            )
          }
          className="max-w-[280px] rounded-md border border-line bg-background px-2 py-1 text-sm"
        >
          <option value="original">
            {t("computerAudio.outputModeOriginal")}
          </option>
          <option value="translate_to_urdu">
            {t("computerAudio.outputModeTranslateToUrdu")}
          </option>
          <option value="translate_to_english">
            {t("computerAudio.outputModeTranslateToEnglish")}
          </option>
          <option value="original_and_translation">
            {t("computerAudio.outputModeOriginalAndTranslation")}
          </option>
        </select>
      </div>
      <TranslationModels selectionLocked={busy} />

      {model && (
        <p className="text-sm">
          {t("computerAudio.model", { name: model.name })}
        </p>
      )}
      {timings.length > 0 && (
        <details className="text-sm text-ink-3">
          <summary className="cursor-pointer">
            {t("computerAudio.modelLoadTimes")}
            {selectedTiming && (
              <> · {seconds.format(selectedTiming.elapsed_ms / 1000)}</>
            )}
          </summary>
          <dl className="mt-2 grid max-w-sm grid-cols-[1fr_auto] gap-x-4 gap-y-1 ps-4">
            {timings.map((timing) => (
              <React.Fragment key={timing.model_id}>
                <dt>{timing.model_name}</dt>
                <dd className="tabular-nums">
                  {seconds.format(timing.elapsed_ms / 1000)}
                </dd>
              </React.Fragment>
            ))}
          </dl>
        </details>
      )}

      <div className="flex flex-wrap items-center gap-2">
        {capturing ? (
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
        <span role="status" className="text-sm">
          {s.status === "preparing" && (
            <span className="text-ink-3">
              {t("overlay.loadingModel")}
              {s.preparingSince !== null && (
                <LoadingTime since={s.preparingSince} format={seconds} />
              )}
            </span>
          )}
          {s.status === "recording" && (
            <span className="inline-flex items-center gap-1.5 rounded-full border border-current px-2 py-0.5 font-medium text-error">
              <span
                aria-hidden="true"
                className="size-2 rounded-full bg-current"
              />
              {t("overlay.recording")}
            </span>
          )}
        </span>
      </div>

      <div className="space-y-2 text-sm">
        <label className="flex items-start gap-2">
          <input
            type="checkbox"
            className="mt-1"
            checked={s.typeIntoApps}
            disabled={capturing}
            onChange={(e) => set({ typeIntoApps: e.target.checked })}
          />
          <span>
            {t(
              platform() === "windows" && s.lockTypingTarget
                ? "computerAudio.typeIntoFirstField"
                : "computerAudio.typeIntoApps",
            )}
          </span>
        </label>
        {platform() === "windows" && s.typeIntoApps && (
          <div className="space-y-1 ps-5">
            <label className="flex items-start gap-2">
              <input
                type="checkbox"
                className="mt-1"
                checked={s.lockTypingTarget}
                disabled={capturing}
                onChange={(e) => set({ lockTypingTarget: e.target.checked })}
              />
              <span>{t("computerAudio.lockTypingTarget")}</span>
            </label>
            {busy && s.typingTargetStatus && (
              <p role="status" className="text-ink-3">
                {t(`computerAudio.typingTarget.${s.typingTargetStatus}`)}
              </p>
            )}
          </div>
        )}
        <div className="flex flex-wrap items-center gap-2">
          <Button
            variant="secondary"
            size="sm"
            onClick={chooseTextFile}
            disabled={capturing}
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
                disabled={capturing}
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
          : s.status === "recording"
            ? t("computerAudio.listening", { count: s.pending })
            : s.pending > 0
              ? t("computerAudio.finishing", { count: s.pending })
              : null}
      </p>
      {s.error && (
        <p className="text-sm text-red-500" role="alert">
          {s.error}
        </p>
      )}

      <textarea
        ref={box}
        dir={s.text ? getTextDirection(s.text) : "auto"}
        rows={14}
        value={s.text}
        onChange={(e) => set({ text: e.target.value })}
        placeholder={t("computerAudio.placeholder")}
        aria-label={t("computerAudio.title")}
        className="transcript-font w-full resize-y rounded-lg border border-line bg-transparent p-3 text-base leading-relaxed focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary"
      />

      <div className="flex flex-wrap gap-2">
        <input
          ref={fontInput}
          type="file"
          accept=".ttf"
          hidden
          onChange={async ({ currentTarget }) => {
            const file = currentTarget.files?.[0];
            currentTarget.value = "";
            if (!file) return;
            setFontStatus("loading");
            try {
              await installLocalUrduFont(file);
              setFontStatus("ready");
            } catch {
              setFontStatus("error");
            }
          }}
        />
        <Button
          variant="secondary"
          size="sm"
          disabled={fontStatus === "loading"}
          onClick={() => fontInput.current?.click()}
        >
          {t("computerAudio.chooseUrduFont")}
        </Button>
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
      {fontStatus && (
        <p className="text-sm text-ink-3" role="status">
          {t(`computerAudio.urduFontStatus.${fontStatus}`)}
        </p>
      )}
    </div>
  );
};
