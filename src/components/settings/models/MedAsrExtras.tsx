/** MedASR decoding mode (Standard vs Enhanced with 6-gram KenLM) and on-demand LM setup. */
import React, { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { openUrl } from "@tauri-apps/plugin-opener";
import { open } from "@tauri-apps/plugin-dialog";
import { commands, type MedAsrLmStatus } from "@/bindings";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { useSettings } from "@/hooks/useSettings";
import { useModelStore } from "@/stores/modelStore";

export const MedAsrExtras: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting, refreshSettings } = useSettings();
  const mode = getSetting("medasr_decoding_mode") ?? "standard";
  const modelDownloaded = useModelStore(
    (s) => !!s.models.find((m) => m.id === "medasr")?.is_downloaded,
  );
  const modelDownloading = useModelStore(
    (s) => "medasr" in s.downloadingModels,
  );
  const modelPercent = useModelStore(
    (s) => s.downloadProgress["medasr"]?.percentage ?? 0,
  );

  const [lmStatus, setLmStatus] = useState<MedAsrLmStatus | null>(null);
  const [dialogOpen, setDialogOpen] = useState(false);
  const [agreed, setAgreed] = useState(false);
  const [hfToken, setHfToken] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const loadStatus = useCallback(async () => {
    const res = await commands.getMedasrLmStatus();
    if (res.status === "ok") {
      setLmStatus(res.data);
    } else {
      setError(res.error);
    }
  }, []);

  useEffect(() => {
    void loadStatus();
  }, [loadStatus]);

  useEffect(() => {
    if (dialogOpen) {
      setAgreed(lmStatus?.licence_accepted ?? false);
      setError(null);
    }
  }, [dialogOpen, lmStatus?.licence_accepted]);

  const selectMode = async (next: "standard" | "enhanced") => {
    setError(null);
    if (next === "enhanced" && !lmStatus?.installed) {
      setDialogOpen(true);
      return;
    }
    const res = await commands.changeMedasrDecodingModeSetting(next);
    if (res.status === "ok") {
      await refreshSettings();
    } else {
      setError(res.error);
    }
  };

  /** MedASR alone: the model, decoded with the built-in greedy CTC. */
  const installStandard = async () => {
    setError(null);
    setBusy(true);
    try {
      const ok = await useModelStore.getState().downloadModel("medasr");
      if (!ok) return;
      const res = await commands.changeMedasrDecodingModeSetting("standard");
      if (res.status === "ok") await refreshSettings();
      else setError(res.error);
    } finally {
      setBusy(false);
    }
  };

  /** MedASR plus the KenLM: the model first, then the LM's licence step. */
  const installComplete = async () => {
    setError(null);
    if (!modelDownloaded) {
      setBusy(true);
      try {
        if (!(await useModelStore.getState().downloadModel("medasr"))) return;
      } finally {
        setBusy(false);
      }
    }
    setDialogOpen(true);
  };

  const ensureLicenceAccepted = async () => {
    const res = await commands.acceptMedasrLmLicence();
    if (res.status !== "ok") {
      setError(res.error);
      return false;
    }
    return true;
  };

  const useImportedLm = async (status: MedAsrLmStatus) => {
    setLmStatus(status);
    const result = await commands.changeMedasrDecodingModeSetting("enhanced");
    if (result.status !== "ok") {
      setError(result.error);
      return;
    }
    await refreshSettings();
    setHfToken("");
    setDialogOpen(false);
  };

  const handleImport = async () => {
    setError(null);
    if (!agreed) return;
    setBusy(true);
    try {
      if (!(await ensureLicenceAccepted())) return;
      const picked = await open({
        multiple: false,
        filters: [{ name: "KenLM", extensions: ["kenlm"] }],
      });
      if (!picked || Array.isArray(picked)) return;
      const res = await commands.importMedasrLm(picked);
      if (res.status === "ok") {
        await useImportedLm(res.data);
      } else {
        setError(res.error);
      }
    } finally {
      setBusy(false);
    }
  };

  const handleDownload = async () => {
    setError(null);
    if (!agreed) return;
    setBusy(true);
    try {
      if (!(await ensureLicenceAccepted())) return;
      const token = hfToken.trim() ? hfToken.trim() : null;
      const res = await commands.downloadMedasrLm(token);
      if (res.status === "ok") {
        await useImportedLm(res.data);
      } else {
        setError(res.error);
      }
    } finally {
      setBusy(false);
    }
  };

  const handleRemoveLm = async () => {
    setError(null);
    setBusy(true);
    try {
      const res = await commands.removeMedasrLm();
      if (res.status === "ok") {
        setLmStatus(res.data);
        await refreshSettings();
      } else {
        setError(res.error);
      }
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="ms-[40px] me-[12px] mb-[8px] flex flex-wrap items-center justify-between gap-[8px] rounded-[8px] border border-line bg-surface-2 px-[12px] py-[8px] text-xs">
      {!modelDownloaded ? (
        <div className="w-full space-y-[4px]">
          <p className="font-medium text-text">
            {t("medasrDecoding.installLabel")}
          </p>
          <div className="flex flex-wrap items-center gap-[8px]">
            <Button
              size="sm"
              disabled={busy || modelDownloading}
              onClick={() => void installStandard()}
            >
              {t("medasrDecoding.standardVariant")}
            </Button>
            <Button
              variant="secondary"
              size="sm"
              disabled={busy || modelDownloading}
              onClick={() => void installComplete()}
            >
              {t("medasrDecoding.completeVariant")}
            </Button>
            <span className="text-ink-3" role="status">
              {modelDownloading
                ? t("medasrDecoding.downloadingModel", {
                    percent: Math.round(modelPercent),
                  })
                : t("medasrDecoding.chooseVariant")}
            </span>
          </div>
          <p className="text-ink-3">{t("medasrDecoding.variantsHint")}</p>
        </div>
      ) : (
        <>
          <div className="flex flex-wrap items-center gap-[8px]">
            <span className="font-medium text-text">
              {t("medasrDecoding.label")}
            </span>
            <div className="inline-flex rounded-[6px] border border-line bg-surface p-[2px]">
              <button
                type="button"
                aria-pressed={mode === "standard"}
                disabled={busy}
                onClick={() => void selectMode("standard")}
                className={`cursor-pointer rounded-[4px] px-[8px] py-[3px] transition-colors ${
                  mode === "standard"
                    ? "bg-logo-primary text-white"
                    : "text-ink-2 hover:text-text"
                }`}
              >
                {t("medasrDecoding.standard")}
              </button>
              <button
                type="button"
                aria-pressed={mode === "enhanced"}
                disabled={busy}
                onClick={() => void selectMode("enhanced")}
                className={`cursor-pointer rounded-[4px] px-[8px] py-[3px] transition-colors ${
                  mode === "enhanced"
                    ? "bg-logo-primary text-white"
                    : "text-ink-2 hover:text-text"
                }`}
              >
                {t("medasrDecoding.enhanced")}
              </button>
            </div>
            <span className="text-ink-3" role="status">
              {lmStatus?.installed
                ? t("medasrDecoding.lmReady")
                : t("medasrDecoding.lmMissing")}
            </span>
          </div>

          <div className="flex items-center gap-[8px]">
            {!lmStatus?.installed ? (
              <Button
                variant="secondary"
                size="sm"
                onClick={() => setDialogOpen(true)}
              >
                {t("medasrDecoding.getLm")}
              </Button>
            ) : (
              <Button
                variant="secondary"
                size="sm"
                disabled={busy}
                onClick={() => void handleRemoveLm()}
              >
                {t("medasrDecoding.removeLm")}
              </Button>
            )}
          </div>
        </>
      )}

      {mode === "enhanced" && lmStatus && !lmStatus.installed && (
        <p className="w-full text-red-500" role="alert">
          {t("medasrDecoding.enhancedUnavailable")}
        </p>
      )}
      {error && !dialogOpen && <p className="w-full text-red-500">{error}</p>}

      <Dialog
        open={dialogOpen}
        onOpenChange={(openState) => !busy && setDialogOpen(openState)}
        title={t("medasrDecoding.dialogTitle")}
        closeLabel={t("settings.models.cancel")}
        footer={
          <>
            <Button
              variant="secondary"
              size="sm"
              disabled={busy}
              onClick={() => setDialogOpen(false)}
            >
              {t("settings.models.cancel")}
            </Button>
            <Button
              variant="secondary"
              size="sm"
              disabled={!agreed || busy}
              onClick={() => void handleImport()}
            >
              {t("medasrDecoding.importFile")}
            </Button>
            <Button
              size="sm"
              disabled={!agreed || busy}
              onClick={() => void handleDownload()}
            >
              {busy
                ? t("medasrDecoding.downloading")
                : t("medasrDecoding.downloadLm")}
            </Button>
          </>
        }
      >
        <div className="space-y-[12px] text-xs text-ink-2">
          <p>{t("medasrDecoding.dialogDescription")}</p>
          <div className="flex flex-wrap gap-[12px]">
            {lmStatus?.licence_url && (
              <button
                type="button"
                onClick={() => openUrl(lmStatus.licence_url)}
                className="cursor-pointer underline underline-offset-[3px] hover:text-text"
              >
                {t("medasrDecoding.viewTerms")}
              </button>
            )}
            {lmStatus?.repo_url && (
              <button
                type="button"
                onClick={() => openUrl(lmStatus.repo_url)}
                className="cursor-pointer underline underline-offset-[3px] hover:text-text"
              >
                {t("medasrDecoding.viewRepo")}
              </button>
            )}
          </div>
          <label className="flex cursor-pointer items-start gap-[8px] text-text">
            <input
              type="checkbox"
              checked={agreed}
              onChange={(e) => setAgreed(e.target.checked)}
              className="mt-[2px]"
            />
            <span>{t("medasrDecoding.agreeTerms")}</span>
          </label>
          <div className="space-y-[4px]">
            <label className="block text-ink-3" htmlFor="medasr-hf-token">
              {t("medasrDecoding.hfTokenLabel")}
            </label>
            <input
              id="medasr-hf-token"
              type="password"
              value={hfToken}
              onChange={(e) => setHfToken(e.target.value)}
              placeholder={t("medasrDecoding.hfTokenPlaceholder")}
              className="w-full rounded-[6px] border border-line bg-surface px-[8px] py-[6px] text-xs text-text focus:outline-none focus:ring-1 focus:ring-logo-primary"
            />
          </div>
          {error && <p className="text-red-500">{error}</p>}
        </div>
      </Dialog>
    </div>
  );
};
