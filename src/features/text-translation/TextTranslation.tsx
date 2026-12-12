import React, { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { save } from "@tauri-apps/plugin-dialog";
import { readText, writeText } from "@tauri-apps/plugin-clipboard-manager";
import { ArrowLeftRight } from "lucide-react";
import { create } from "zustand";
import { persist } from "zustand/middleware";
import { commands } from "@/bindings";
import { Button } from "@/components/ui/Button";
import { useManagedDetails } from "@/components/settings/models/managedModels";
import "@/lib/utils/transcriptFont";

type Direction = "en_ur" | "ur_en";

const AUTO_DELAY_MS = 900;

const MODELS: Record<Direction, { id: string; nameKey: string }> = {
  en_ur: {
    id: "indictrans2-en-ur-int8",
    nameKey: "textTranslation.modelEnglishToUrdu",
  },
  ur_en: {
    id: "indictrans2-ur-en-int8",
    nameKey: "textTranslation.modelUrduToEnglish",
  },
};

interface PageState {
  direction: Direction;
  auto: boolean;
  source: string;
  output: string;
}

/**
 * Kept outside the page so the text survives opening another page. Only the
 * direction and the auto-translate choice persist across restarts.
 */
const usePage = create<PageState>()(
  persist(
    (): PageState => ({
      direction: "en_ur",
      auto: false,
      source: "",
      output: "",
    }),
    {
      name: "bolai-text-translation",
      partialize: ({ direction, auto }) => ({ direction, auto }),
    },
  ),
);

const set = usePage.setState;

let requestCounter = 0;

const message = (error: unknown) =>
  error instanceof Error ? error.message : String(error);

interface BoxProps {
  id: string;
  label: string;
  urdu: boolean;
  value: string;
  placeholder: string;
  readOnly?: boolean;
  onChange?: (value: string) => void;
}

/** Urdu is always right to left in Nastaleeq, whatever the page's language. */
const TextBox: React.FC<BoxProps> = ({
  id,
  label,
  urdu,
  value,
  placeholder,
  readOnly,
  onChange,
}) => (
  <textarea
    id={id}
    aria-label={label}
    lang={urdu ? "ur" : "en"}
    dir={urdu && (value || !readOnly) ? "rtl" : "ltr"}
    value={value}
    readOnly={readOnly}
    placeholder={placeholder}
    onChange={onChange ? (e) => onChange(e.target.value) : undefined}
    className={`transcript-font h-80 w-full resize-y rounded-lg border border-line p-3 text-base focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary ${
      readOnly ? "bg-wash" : "bg-transparent"
    } leading-relaxed`}
  />
);

export const TextTranslation: React.FC = () => {
  const { t } = useTranslation();
  const { direction, auto, source, output } = usePage();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const activeRequest = useRef(0);

  const model = MODELS[direction];
  const details = useManagedDetails(model.id);
  const installed = details?.installed ?? false;

  const sourceUrdu = direction === "ur_en";
  const sourceName = t(
    sourceUrdu ? "textTranslation.urdu" : "textTranslation.english",
  );
  const outputName = t(
    sourceUrdu ? "textTranslation.english" : "textTranslation.urdu",
  );

  const translate = useCallback(async (text: string, dir: Direction) => {
    if (!text.trim()) return;
    const id = ++requestCounter;
    activeRequest.current = id;
    setBusy(true);
    setError(null);
    setNote(null);
    try {
      const result = await commands.translateText(
        text,
        dir === "en_ur" ? "urdu" : "english",
        id,
      );
      if (activeRequest.current !== id) return;
      if (result.status === "ok") {
        set({ output: result.data });
      } else {
        // A failure never leaves a stale or source-language "translation".
        set({ output: "" });
        setError(result.error);
      }
    } catch (e) {
      if (activeRequest.current !== id) return;
      set({ output: "" });
      setError(message(e));
    } finally {
      if (activeRequest.current === id) setBusy(false);
    }
  }, []);

  const stop = useCallback(() => {
    activeRequest.current = ++requestCounter;
    setBusy(false);
    void commands.cancelTextTranslation();
  }, []);

  // Automatic translation, once typing pauses.
  useEffect(() => {
    if (!auto || !installed) return;
    if (!source.trim()) {
      stop();
      set({ output: "" });
      return;
    }
    const timer = window.setTimeout(
      () => void translate(source, direction),
      AUTO_DELAY_MS,
    );
    return () => window.clearTimeout(timer);
  }, [auto, installed, source, direction, translate, stop]);

  // Leaving the page must not leave inference running for nobody.
  useEffect(() => () => void commands.cancelTextTranslation(), []);

  const swap = () => {
    stop();
    setError(null);
    setNote(null);
    set({
      direction: direction === "en_ur" ? "ur_en" : "en_ur",
      // A finished translation becomes the new source; with none, the typed
      // text stays and the direction check reports a mismatch if any.
      source: output || source,
      output: output ? source : "",
    });
  };

  const changeSource = (value: string) => {
    set({ source: value });
    setNote(null);
  };

  const clear = () => {
    stop();
    setError(null);
    setNote(null);
    set({ source: "", output: "" });
  };

  const paste = async () => {
    try {
      const text = await readText();
      changeSource(text);
      setError(null);
    } catch (e) {
      setError(t("textTranslation.pasteFailed", { message: message(e) }));
    }
  };

  const copy = async (text: string) => {
    try {
      await writeText(text);
      setNote(t("textTranslation.copied"));
    } catch (e) {
      setError(t("textTranslation.copyFailed", { message: message(e) }));
    }
  };

  const saveOutput = async () => {
    const path = await save({
      filters: [{ name: "Text", extensions: ["txt"] }],
      defaultPath: "translation.txt",
    });
    if (!path) return;
    const result = await commands.saveTextFile(path, output);
    if (result.status === "ok") {
      setNote(t("textTranslation.saved"));
    } else {
      setError(t("textTranslation.saveFailed", { message: result.error }));
    }
  };

  return (
    <div className="mx-auto w-full max-w-5xl space-y-4 px-[12px]">
      <h1 className="text-xl font-semibold">{t("textTranslation.title")}</h1>
      <p className="text-sm text-ink-3">{t("textTranslation.description")}</p>

      <div className="flex flex-wrap items-center gap-3 text-sm">
        <span className="font-medium">{sourceName}</span>
        <Button
          variant="secondary"
          size="sm"
          onClick={swap}
          aria-label={t("textTranslation.swap")}
          title={t("textTranslation.swap")}
        >
          <ArrowLeftRight size={16} aria-hidden="true" />
        </Button>
        <span className="font-medium">{outputName}</span>
        <span className="text-ink-3">
          {t("textTranslation.modelUsed", { name: t(model.nameKey) })}
        </span>
      </div>

      {details && !installed && (
        <p className="text-sm text-error" role="alert">
          {t("textTranslation.modelMissing", { name: t(model.nameKey) })}
        </p>
      )}

      <div className="grid gap-4 md:grid-cols-2">
        <div className="space-y-2">
          <label htmlFor="text-translation-source" className="text-sm">
            {t("textTranslation.sourceLabel", { language: sourceName })}
          </label>
          <TextBox
            id="text-translation-source"
            label={t("textTranslation.sourceLabel", { language: sourceName })}
            urdu={sourceUrdu}
            value={source}
            placeholder={t("textTranslation.sourcePlaceholder")}
            onChange={changeSource}
          />
          <div className="flex flex-wrap gap-2">
            <Button variant="secondary" size="sm" onClick={() => void paste()}>
              {t("textTranslation.paste")}
            </Button>
            <Button
              variant="secondary"
              size="sm"
              disabled={!source}
              onClick={() => void copy(source)}
            >
              {t("textTranslation.copySource")}
            </Button>
            <Button
              variant="secondary"
              size="sm"
              disabled={!source && !output}
              onClick={clear}
            >
              {t("textTranslation.clear")}
            </Button>
          </div>
        </div>

        <div className="space-y-2">
          <label htmlFor="text-translation-output" className="text-sm">
            {t("textTranslation.outputLabel", { language: outputName })}
          </label>
          <TextBox
            id="text-translation-output"
            label={t("textTranslation.outputLabel", { language: outputName })}
            urdu={!sourceUrdu}
            value={output}
            placeholder={t("textTranslation.outputPlaceholder")}
            readOnly
          />
          <div className="flex flex-wrap gap-2">
            <Button
              variant="secondary"
              size="sm"
              disabled={!output}
              onClick={() => void copy(output)}
            >
              {t("textTranslation.copyOutput")}
            </Button>
            <Button
              variant="secondary"
              size="sm"
              disabled={!output}
              onClick={() => void saveOutput()}
            >
              {t("textTranslation.save")}
            </Button>
          </div>
        </div>
      </div>

      <div className="flex flex-wrap items-center gap-4">
        <Button
          onClick={() => void translate(source, direction)}
          disabled={busy || !source.trim() || !installed}
        >
          {busy
            ? t("textTranslation.translating")
            : t("textTranslation.translate")}
        </Button>
        <label className="flex items-center gap-2 text-sm">
          <input
            type="checkbox"
            checked={auto}
            onChange={(e) => set({ auto: e.target.checked })}
          />
          {t("textTranslation.auto")}
        </label>
        <span role="status" className="text-sm text-ink-3">
          {busy ? t("textTranslation.translating") : note}
        </span>
      </div>

      {error && (
        <p className="text-sm text-red-500" role="alert">
          {t("textTranslation.error", { message: error })}
        </p>
      )}
    </div>
  );
};

export default TextTranslation;
