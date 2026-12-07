import React from "react";
import { useTranslation } from "react-i18next";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { LanguageSelector } from "../LanguageSelector";
import { TranslateToEnglish } from "../TranslateToEnglish";
import { useModelStore } from "../../../stores/modelStore";
import { useLibrary } from "@/features/registry/useLibrary";
import type { ModelInfo } from "@/bindings";
import { SettingContainer } from "../../ui/SettingContainer";
import { useSettings } from "@/hooks/useSettings";
import {
  LANGUAGES,
  languageName,
  languagesOf,
} from "@/lib/constants/languages";

export const ModelSettingsCard: React.FC = () => {
  const { t, i18n } = useTranslation();
  const { getSetting, updateSetting } = useSettings();
  const { currentModel, models } = useModelStore();
  const { active, activeId } = useLibrary();

  const currentModelInfo = models.find((m: ModelInfo) => m.id === currentModel);

  const showLanguageSelector =
    currentModelInfo?.supports_language_selection ?? false;
  const supportsTranslation = currentModelInfo?.supports_translation ?? false;
  const hasAnySettings = showLanguageSelector || supportsTranslation;

  // A library model replaces the built-in one, so only what its worker
  // honours is offered: language and translation for Whisper (CTranslate2),
  // language for Canary, nothing for the rest.
  if (activeId) {
    if (!active) return null;
    const whisper = active.model.format.startsWith("c_translate");
    const canary = active.model.architecture === "indic_canary";
    if (!whisper && !canary) return null;
    return (
      <SettingsGroup
        title={t("settings.modelSettings.title", { model: active.model.name })}
      >
        <SettingContainer
          title={t("settings.general.language.title")}
          description={t("settings.general.language.description")}
          descriptionMode="tooltip"
          grouped={true}
        >
          <select
            className="max-w-[260px] rounded-md border border-line bg-background px-2 py-1 text-sm"
            value={getSetting("selected_language") || "auto"}
            onChange={(e) =>
              void updateSetting("selected_language", e.target.value)
            }
          >
            <option value="auto">{t("settings.general.language.auto")}</option>
            {languagesOf(
              canary
                ? active.model.languages?.length
                  ? active.model.languages
                  : ["en", "ur"]
                : LANGUAGES.map((l) => l.code),
            ).map((l) => (
              <option key={l.code} value={l.code}>
                {languageName(l.code, i18n.language)}
              </option>
            ))}
          </select>
        </SettingContainer>
        {whisper && (
          <TranslateToEnglish descriptionMode="tooltip" grouped={true} />
        )}
      </SettingsGroup>
    );
  }

  // Don't render anything if no model is selected or no settings available
  if (!currentModel || !currentModelInfo || !hasAnySettings) {
    return null;
  }

  return (
    <SettingsGroup
      title={t("settings.modelSettings.title", {
        model: currentModelInfo.name,
      })}
    >
      {showLanguageSelector && (
        <LanguageSelector
          descriptionMode="tooltip"
          grouped={true}
          modelId={currentModelInfo.id}
          supportedLanguages={currentModelInfo.supported_languages}
        />
      )}
      {supportsTranslation && (
        <TranslateToEnglish descriptionMode="tooltip" grouped={true} />
      )}
    </SettingsGroup>
  );
};
