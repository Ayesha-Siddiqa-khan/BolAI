import React from "react";
import { useTranslation } from "react-i18next";
import { ToggleSwitch } from "../ui/ToggleSwitch";
import { useSettings } from "../../hooks/useSettings";

interface ContinuousDictationProps {
  descriptionMode?: "inline" | "tooltip";
  grouped?: boolean;
}

/** Hands-free: a locked session is cut at each pause and pasted phrase by phrase. */
export const ContinuousDictation: React.FC<ContinuousDictationProps> =
  React.memo(({ descriptionMode = "tooltip", grouped = false }) => {
    const { t } = useTranslation();
    const { getSetting, updateSetting, isUpdating } = useSettings();
    return (
      <ToggleSwitch
        checked={getSetting("continuous_dictation") || false}
        onChange={(enabled) => updateSetting("continuous_dictation", enabled)}
        isUpdating={isUpdating("continuous_dictation")}
        label={t("settings.general.continuousDictation.label")}
        description={t("settings.general.continuousDictation.description")}
        descriptionMode={descriptionMode}
        grouped={grouped}
      />
    );
  });
