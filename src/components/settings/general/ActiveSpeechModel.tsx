import React from "react";
import { useTranslation } from "react-i18next";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { SettingContainer } from "../../ui/SettingContainer";
import { useLibrary } from "@/features/registry/useLibrary";
import { useModelStore } from "@/stores/modelStore";
import { useSettings } from "@/hooks/useSettings";

const LIBRARY = "library:";
const BUILT_IN = "builtin:";
const URDU_ENGINES: Record<string, string> = {
  "indic-lekhan-urdu-int8": "Sherpa ONNX",
  "espnet-urdu-asr": "ESPnet",
  "indic-transcribe-core-onnx": "ONNX Runtime",
  "indicconformer-urdu-onnx": "ONNX Runtime",
};

/** What dictation uses right now, and a switch between installed models. */
export const ActiveSpeechModel: React.FC = () => {
  const { t } = useTranslation();
  const { snap, active, activeId, select, clear, error, reload } = useLibrary();
  const { currentModel, models, selectModel } = useModelStore();
  const { getSetting } = useSettings();

  const downloaded = models.filter((m) => m.is_downloaded);
  // Only library models that have really transcribed here, plus the active one.
  const library = (snap?.models ?? []).filter(
    (m) =>
      m.model.task === "speech_recognition" &&
      (m.status === "verified" || m.model.id === activeId),
  );
  const builtIn = models.find((m) => m.id === currentModel);
  const urduEngine =
    builtIn?.source === "Managed" ? URDU_ENGINES[builtIn.id] : undefined;
  const engine = activeId
    ? snap?.runtimes.find((r) => active?.runtime_ids.includes(r.runtime.id))
        ?.runtime.name
    : (urduEngine ?? "transcribe.cpp");
  const language =
    !activeId && urduEngine
      ? "ur"
      : (getSetting("selected_language") ?? "auto");

  const onChange = async (value: string) => {
    if (value.startsWith(LIBRARY)) {
      await select(value.slice(LIBRARY.length));
    } else {
      if (activeId) await clear();
      await selectModel(value.slice(BUILT_IN.length));
    }
    await reload();
  };

  const row = (label: string, value: string) => (
    <div className="flex justify-between gap-3 px-4 py-2 text-sm">
      <span className="text-ink-3">{label}</span>
      <span dir="auto">{value}</span>
    </div>
  );

  return (
    <SettingsGroup title={t("settings.activeModel.title")}>
      <SettingContainer
        title={t("settings.activeModel.model")}
        description={t("settings.activeModel.modelDescription")}
        descriptionMode="tooltip"
        grouped={true}
      >
        <select
          className="max-w-[260px] rounded-md border border-line bg-background px-2 py-1 text-sm"
          value={
            activeId ? LIBRARY + activeId : BUILT_IN + (currentModel ?? "")
          }
          onChange={(e) => void onChange(e.target.value)}
        >
          {!activeId && !builtIn && <option value={BUILT_IN}>–</option>}
          {downloaded.map((m) => (
            <option key={m.id} value={BUILT_IN + m.id}>
              {m.name}
            </option>
          ))}
          {library.map((m) => (
            <option key={m.model.id} value={LIBRARY + m.model.id}>
              {m.model.name}
            </option>
          ))}
        </select>
      </SettingContainer>
      {engine && row(t("settings.activeModel.engine"), engine)}
      {row(
        t("settings.activeModel.language"),
        language === "auto" ? t("settings.activeModel.automatic") : language,
      )}
      {activeId &&
        active &&
        row(
          t("settings.activeModel.readiness"),
          t(`registry.modelStatus.${active.status}`),
        )}
      {row(
        t("settings.activeModel.processing"),
        t("settings.activeModel.local"),
      )}
      {error && <p className="px-4 py-2 text-sm text-red-500">{error}</p>}
    </SettingsGroup>
  );
};
