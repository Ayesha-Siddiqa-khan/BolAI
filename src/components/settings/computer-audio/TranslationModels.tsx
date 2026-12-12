/** The two IndicTrans2 bundles Computer Audio uses to translate its output. */
import React, { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { commands } from "@/bindings";
import { Button } from "@/components/ui/Button";
import { formatModelSize } from "@/lib/utils/format";
import { useModelStore } from "@/stores/modelStore";
import {
  LicenceDialog,
  markInstallStart,
  useLicenceRequest,
  useManagedDetails,
} from "../models/managedModels";

const MODELS = [
  {
    id: "indictrans2-en-ur-int8",
    key: "computerAudio.translation.englishToUrdu",
  },
  {
    id: "indictrans2-ur-en-int8",
    key: "computerAudio.translation.urduToEnglish",
  },
] as const;

const TranslationModel: React.FC<{
  id: string;
  label: string;
  version: number;
  refresh: () => void;
}> = ({ id, label, version, refresh }) => {
  const { t } = useTranslation();
  const details = useManagedDetails(id, `${version}`);
  const downloading = useModelStore((s) => id in s.downloadingModels);
  const verifying = useModelStore((s) => id in s.verifyingModels);
  const percent = useModelStore((s) => s.downloadProgress[id]?.percentage ?? 0);

  const install = () => {
    useLicenceRequest.setState({
      request: {
        id,
        accept: () => {
          markInstallStart(id);
          void useModelStore
            .getState()
            .downloadModel(id)
            .then((ok) => {
              if (ok) refresh();
            });
        },
      },
    });
  };

  const remove = async () => {
    const ok = await useModelStore.getState().deleteModel(id);
    if (ok) refresh();
  };

  const state = downloading
    ? t("managedModels.installing")
    : verifying
      ? t("managedModels.checking")
      : details?.installed
        ? t("managedModels.installed")
        : t("managedModels.notInstalled");

  return (
    <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-line px-3 py-2 text-sm">
      <div className="min-w-0">
        <p className="font-medium">
          {label}
          {details && (
            <span className="ms-2 text-xs font-normal text-ink-3 tabular-nums">
              {formatModelSize(Math.round(details.weight_bytes / 1e6))}
            </span>
          )}
        </p>
        <p role="status" className="text-xs text-ink-3 tabular-nums">
          {downloading || verifying
            ? `${state} · ${Math.round(percent)}%`
            : state}
        </p>
      </div>
      {downloading || verifying ? (
        <Button
          variant="secondary"
          size="sm"
          onClick={() => void useModelStore.getState().cancelDownload(id)}
        >
          {t("computerAudio.translation.cancel")}
        </Button>
      ) : details?.installed ? (
        <Button variant="secondary" size="sm" onClick={() => void remove()}>
          {t("computerAudio.translation.remove")}
        </Button>
      ) : (
        <Button variant="secondary" size="sm" onClick={install}>
          {t("computerAudio.translation.download")}
        </Button>
      )}
    </div>
  );
};

/** Both directions, under the output-mode selector. */
export const TranslationModels: React.FC = () => {
  const { t } = useTranslation();
  const [version, setVersion] = useState(0);
  const refresh = () => setVersion((v) => v + 1);

  // The details are cached by version, so refresh once a download ends.
  const activeDownloads = useModelStore(
    (s) => Object.keys(s.downloadingModels).length,
  );
  useEffect(() => {
    if (activeDownloads === 0) refresh();
    // Only the end of an install matters here.
  }, [activeDownloads]);

  return (
    <div className="space-y-2">
      <p className="text-sm font-medium">
        {t("computerAudio.translation.heading")}
      </p>
      <p className="text-xs text-ink-3">
        {t("computerAudio.translation.description")}
      </p>
      {MODELS.map((model) => (
        <TranslationModel
          key={model.id}
          id={model.id}
          label={t(model.key)}
          version={version}
          refresh={refresh}
        />
      ))}
      <LicenceDialog />
    </div>
  );
};
