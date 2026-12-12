import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { openUrl } from "@tauri-apps/plugin-opener";
import { arch, platform } from "@tauri-apps/plugin-os";
import { ModelTableContext } from "@/components/shared/modelTable/context";
import { makeGrading } from "@/lib/models/grading";
import { downloadStateOf } from "@/lib/models/downloadState";
import { useModelStore } from "@/stores/modelStore";
import { useSettingsStore } from "@/stores/settingsStore";
import { CatalogueModelRow } from "../models/ModelRow";
import {
  LicenceDialog,
  markInstallStart,
  ProgressStrip,
  useLicenceRequest,
  useManagedDetails,
} from "../models/managedModels";

export const TRANSLATION_MODELS = [
  {
    id: "indictrans2-en-ur-int8",
    nameKey: "computerAudio.translation.englishToUrdu",
    mode: "translate_to_urdu",
  },
  {
    id: "indictrans2-ur-en-int8",
    nameKey: "computerAudio.translation.urduToEnglish",
    mode: "translate_to_english",
  },
  {
    id: "seamless-streaming",
    nameKey: "computerAudio.translation.seamless.name",
    mode: null,
  },
] as const;

export type TranslationEntry = (typeof TRANSLATION_MODELS)[number];

const CHANGE_MODE = "computer_audio_output_mode";

export const TranslationCatalogueRow: React.FC<{
  entry: TranslationEntry;
  selectionLocked?: boolean;
}> = ({ entry, selectionLocked = false }) => {
  const { t } = useTranslation();
  const { id, mode, nameKey } = entry;
  const supported =
    mode !== null && platform() === "windows" && arch() === "x86_64";
  const [version, setVersion] = useState(0);
  const state = useModelStore((s) => downloadStateOf(s, id).state);
  const outputMode = useSettingsStore((s) => s.settings?.[CHANGE_MODE]);
  const storage = useSettingsStore((s) => s.settings?.managed_storage_dir);
  const details = useManagedDetails(
    mode ? id : null,
    JSON.stringify([version, storage, state]),
  );
  const place = !supported
    ? "unavailable"
    : state === "downloading" || state === "checking"
      ? state
      : !details
        ? "loading"
        : details.installed
          ? outputMode === mode || outputMode === "original_and_translation"
            ? "active"
            : "ready"
          : "remote";

  const pick = () => {
    if (place === "ready" && mode) {
      const settings = useSettingsStore.getState();
      if (selectionLocked || settings.isUpdatingKey(CHANGE_MODE)) return;
      void settings.updateSetting(CHANGE_MODE, mode);
    } else if (place === "remote") {
      useLicenceRequest.setState({
        request: {
          id,
          accept: () => {
            markInstallStart(id);
            void useModelStore.getState().downloadModel(id);
          },
        },
      });
    }
  };

  const remove = async () => {
    if (await useModelStore.getState().deleteModel(id)) {
      setVersion((value) => value + 1);
    }
  };

  return (
    <div>
      <CatalogueModelRow
        entry={{
          id,
          name: t(nameKey),
          description: !mode
            ? t("computerAudio.translation.seamless.unavailable")
            : supported
              ? t(
                  mode === "translate_to_urdu"
                    ? "computerAudio.outputModeTranslateToUrdu"
                    : "computerAudio.outputModeTranslateToEnglish",
                )
              : t("computerAudio.translation.windowsOnly"),
          sizeMb: Math.round((details?.weight_bytes ?? 0) / 1e6),
          languages: [],
          streaming: false,
          translate: false,
          quant: null,
          kind: "catalog",
        }}
        place={place}
        onPick={pick}
        onCancel={() => void useModelStore.getState().cancelDownload(id)}
        onRemove={details?.installed ? () => void remove() : undefined}
        managed
        translation
        selectionLocked={selectionLocked}
      />
      {mode ? (
        <ProgressStrip id={id} weightBytes={details?.weight_bytes} />
      ) : (
        <div className="ms-[42px] me-[14px] flex flex-wrap gap-x-3 text-xs text-ink-3">
          <button
            type="button"
            className="underline hover:text-text"
            onClick={() =>
              void openUrl("https://huggingface.co/facebook/seamless-streaming")
            }
          >
            {t("computerAudio.translation.seamless.requirements")}
          </button>
          <button
            type="button"
            className="underline hover:text-text"
            onClick={() =>
              void openUrl("https://creativecommons.org/licenses/by-nc/4.0/")
            }
          >
            {t("computerAudio.translation.seamless.licence")}
          </button>
        </div>
      )}
    </div>
  );
};

const translationTable = {
  grading: makeGrading([], "cpu", []),
  actions: true,
  highlighted: null,
};

export const TranslationModels: React.FC<{ selectionLocked?: boolean }> = ({
  selectionLocked,
}) => {
  const { t } = useTranslation();
  return (
    <section aria-label={t("computerAudio.translation.heading")}>
      <h2 className="text-sm font-medium">
        {t("computerAudio.translation.heading")}
      </h2>
      <p className="text-xs text-ink-3">
        {t("computerAudio.translation.description")}
      </p>
      <ModelTableContext.Provider value={translationTable}>
        <div className="flex flex-col gap-[4px]">
          {TRANSLATION_MODELS.map((entry) => (
            <TranslationCatalogueRow
              key={entry.id}
              entry={entry}
              selectionLocked={selectionLocked}
            />
          ))}
        </div>
      </ModelTableContext.Provider>
      <LicenceDialog />
    </section>
  );
};
