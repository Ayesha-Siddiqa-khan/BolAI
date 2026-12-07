import React from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/Button";
import { useLibrary } from "./useLibrary";

/**
 * Speech models from the user's library, on the Models page. Selecting one
 * makes dictation use it instead of the built-in model. There is deliberately
 * no delete action: library files are never modified.
 */
export const LibraryModels: React.FC = () => {
  const { t } = useTranslation();
  const { snap, activeId, autoPick, error, select, clear, setAutoPick } =
    useLibrary();

  const speech =
    snap?.models.filter((m) => m.model.task === "speech_recognition") ?? [];

  return (
    <div className="mx-[12px] mb-[16px] rounded-lg border border-line p-4 space-y-3">
      <div>
        <h2 className="text-sm font-semibold">{t("registry.models.title")}</h2>
        <p className="text-sm text-ink-3">{t("registry.models.description")}</p>
      </div>
      <label className="flex items-start gap-2 text-sm">
        <input
          type="checkbox"
          className="mt-1"
          checked={autoPick}
          onChange={(e) => setAutoPick(e.target.checked)}
        />
        <span>
          <span className="font-medium">{t("registry.models.autoPick")}</span>
          <span className="block text-ink-3">
            {t("registry.models.autoPickHint")}
          </span>
        </span>
      </label>
      {speech.length === 0 && (
        <p className="text-sm text-ink-3">{t("registry.models.empty")}</p>
      )}
      <ul className="space-y-2">
        {speech.map((m) => {
          // Workers exist for CTranslate2 speech models and ONNX transducers.
          const arch = m.model.architecture ?? "";
          const usable =
            String(m.model.format).startsWith("c_translate") ||
            m.model.format === "kaldi" ||
            m.model.format === "fermion" ||
            m.model.format === "bark" ||
            (m.model.format === "onnx" &&
              (arch === "onnx-transducer" ||
                arch === "indic_canary" ||
                arch.startsWith("nemo-conformer")));
          const isActive = activeId === m.model.id;
          return (
            <li
              key={m.model.id}
              className="flex items-center justify-between gap-3 text-sm"
            >
              <span>
                <span className="font-medium">{m.model.name}</span>{" "}
                <span className="text-ink-3">
                  {t(`registry.modelStatus.${m.status}`)}
                </span>
              </span>
              {isActive ? (
                <span className="text-ink-2">
                  {t("registry.models.active")}
                </span>
              ) : (
                <Button
                  variant="secondary"
                  size="sm"
                  disabled={!usable}
                  title={
                    usable ? undefined : t("registry.models.needsApproval")
                  }
                  onClick={() => select(m.model.id)}
                >
                  {t("registry.models.use")}
                </Button>
              )}
            </li>
          );
        })}
      </ul>
      {activeId && (
        <Button variant="secondary" size="sm" onClick={clear}>
          {t("registry.models.stop")}
        </Button>
      )}
      {error && <p className="text-sm text-red-500">{error}</p>}
    </div>
  );
};

export default LibraryModels;
