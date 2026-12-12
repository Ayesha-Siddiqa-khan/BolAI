import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { ToggleSwitch } from "../ui/ToggleSwitch";
import { useSettings } from "../../hooks/useSettings";
import { commands, type VadTuning } from "@/bindings";
import { Button } from "../ui/Button";

const defaults: VadTuning = {
  threshold: null,
  speech_ms: null,
  silence_ms: null,
  padding_ms: null,
};

interface VoiceActivityDetectionProps {
  descriptionMode?: "tooltip" | "inline";
  grouped?: boolean;
}

export const VoiceActivityDetection: React.FC<VoiceActivityDetectionProps> = ({
  descriptionMode = "tooltip",
  grouped = false,
}) => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating, refreshSettings } =
    useSettings();
  const enabled = getSetting("vad_enabled") ?? true;
  const tuning = getSetting("vad_tuning") ?? defaults;
  const engine = getSetting("vad_backend") ?? "silero";
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const base = "settings.advanced.voiceActivityDetection" as const;

  const save = async (value: VadTuning, restore = false) => {
    setBusy(true);
    setError(null);
    try {
      const result = await commands.changeVadTuningSetting(value, restore);
      if (result.status === "error") setError(result.error);
      else await refreshSettings();
    } finally {
      setBusy(false);
    }
  };

  const fields = [
    ["threshold", "threshold", engine === "silero" ? 0.3 : 0.5, 0, 1, 0.01],
    ["speech_ms", "speech", 60, 1, 2000, 1],
    ["silence_ms", "silence", 450, 1, 5000, 1],
    ["padding_ms", "padding", 450, 0, 2000, 1],
  ] as const;

  return (
    <>
      <ToggleSwitch
        checked={enabled}
        onChange={(enabled) => updateSetting("vad_enabled", enabled)}
        isUpdating={isUpdating("vad_enabled") || busy}
        label={t(`${base}.title`)}
        description={t(`${base}.description`)}
        descriptionMode={descriptionMode}
        grouped={grouped}
      />
      {enabled && (engine === "silero" || engine === "earshot") && (
        <details className="px-4 py-3 text-sm">
          <summary className="cursor-pointer">{t(`${base}.tuning`)}</summary>
          <p className="my-2 text-ink-2">{t(`${base}.defaultsHint`)}</p>
          <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
            {fields.map(([key, label, defaultValue, min, max, step]) => (
              <label
                key={key}
                className="flex items-center justify-between gap-2"
              >
                {t(`${base}.${label}`)}
                <input
                  className="w-24 rounded border border-line bg-surface px-2 py-1 text-text"
                  type="number"
                  min={min}
                  max={max}
                  step={step}
                  placeholder={String(defaultValue)}
                  key={`${key}-${tuning[key] ?? "default"}`}
                  defaultValue={tuning[key] ?? ""}
                  disabled={busy}
                  onKeyDown={(event) => {
                    if (event.key === "Enter") event.currentTarget.blur();
                  }}
                  onBlur={(event) => {
                    const field = event.currentTarget;
                    if (!field.reportValidity()) return;
                    const value =
                      field.value === "" ? null : field.valueAsNumber;
                    if (value !== (tuning[key] ?? null)) {
                      void save({ ...tuning, [key]: value });
                    }
                  }}
                />
              </label>
            ))}
          </div>
        </details>
      )}
      <div className="px-4 pb-3">
        <Button
          size="sm"
          variant="secondary"
          disabled={busy}
          onClick={() => void save(defaults, true)}
        >
          {t(`${base}.restore`)}
        </Button>
        {error && (
          <p role="alert" className="mt-2 text-sm text-red-500">
            {error}
          </p>
        )}
      </div>
    </>
  );
};
