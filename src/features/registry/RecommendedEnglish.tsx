import React from "react";
import { useTranslation } from "react-i18next";
import { openUrl } from "@tauri-apps/plugin-opener";
import { Button } from "@/components/ui/Button";
import { useLibrary } from "./useLibrary";

// Facts from each model's own card and licence files. Published figures, not
// measurements made on this computer.
const CATALOGUE = [
  {
    name: "Phonon 2.5 English",
    format: "fermion",
    folder: "phonon-2.5-english",
    weights: "157.6 MB",
    engine: "Fermion Research (CPU)",
    licence: "CC BY 4.0",
    benchmark:
      "4.82% WER, publisher-scored on the seven Open ASR Leaderboard test sets",
    url: "https://huggingface.co/FermionResearch/Phonon-2.5-English",
  },
  {
    name: "Underdog Bark 3.0 Clean",
    format: "bark",
    folder: "underdog-bark-3.0-clean",
    weights: "180 MB",
    engine: "Bark loader (PyTorch, CPU)",
    licence: "CC BY-NC 4.0 (non-commercial)",
    benchmark: "4.08% WER, DisfluencySpeech (cleaned transcripts)",
    url: "https://huggingface.co/ConwayResearch/Underdog-Bark-3.0-Clean",
  },
] as const;

/**
 * The two lightweight English models. Managed download is not built yet, so
 * a model is offered only when its files are already in My Models.
 */
export const RecommendedEnglish: React.FC = () => {
  const { t } = useTranslation();
  const { snap, activeId, select, error } = useLibrary();

  return (
    <div className="mx-[12px] mb-[16px] rounded-lg border border-line p-4 space-y-3">
      <h2 className="text-sm font-semibold">
        {t("registry.recommended.title")}
      </h2>
      <p className="text-sm text-ink-3">{t("registry.recommended.note")}</p>
      <ul className="space-y-3">
        {CATALOGUE.map((item) => {
          const found = snap?.models.find(
            (m) =>
              m.model.format === item.format &&
              m.model.path.toLowerCase().endsWith(item.folder),
          );
          const facts: [string, string][] = [
            [t("registry.recommended.weights"), item.weights],
            [t("registry.recommended.engine"), item.engine],
            [t("registry.recommended.licence"), item.licence],
            [t("registry.recommended.benchmark"), item.benchmark],
            [
              t("registry.recommended.status"),
              found
                ? t(`registry.modelStatus.${found.status}`)
                : t("registry.recommended.notFound"),
            ],
          ];
          return (
            <li key={item.url} className="rounded-md border border-line p-3">
              <p className="text-sm font-medium" dir="ltr">
                {item.name}
              </p>
              <dl className="mt-1 grid grid-cols-[auto_1fr] gap-x-3 text-xs">
                {facts.map(([label, value]) => (
                  <React.Fragment key={label}>
                    <dt className="text-ink-3">{label}</dt>
                    <dd>{value}</dd>
                  </React.Fragment>
                ))}
              </dl>
              <div className="mt-2 flex gap-2">
                {found && found.model.id !== activeId && (
                  <Button size="sm" onClick={() => select(found.model.id)}>
                    {t("registry.models.use")}
                  </Button>
                )}
                {found?.model.id === activeId && (
                  <span className="text-sm text-ink-2">
                    {t("registry.models.active")}
                  </span>
                )}
                <Button
                  size="sm"
                  variant="secondary"
                  onClick={() => openUrl(item.url)}
                >
                  {t("registry.recommended.card")}
                </Button>
              </div>
            </li>
          );
        })}
      </ul>
      {error && <p className="text-sm text-red-500">{error}</p>}
    </div>
  );
};
