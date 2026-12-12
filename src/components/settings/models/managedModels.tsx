/** The models BOL AI installs itself: licence gate, sizes and paths. */
import React, { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { openUrl } from "@tauri-apps/plugin-opener";
import { open } from "@tauri-apps/plugin-dialog";
import { create } from "zustand";
import { commands, type ManagedModelDetails } from "@/bindings";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { formatModelSize } from "@/lib/utils/format";
import { useModelStore } from "@/stores/modelStore";

/** The licence question waiting to be answered, and what to do on "yes". */
export const useLicenceRequest = create<{
  request: { id: string; accept: () => void } | null;
}>(() => ({ request: null }));

const size = (bytes: number) => formatModelSize(Math.round(bytes / 1e6));

/** Details of one model; reloads whenever `version` changes. */
export const useManagedDetails = (id: string | null, version = "") => {
  const [details, setDetails] = useState<ManagedModelDetails | null>(null);
  useEffect(() => {
    if (!id) {
      setDetails(null);
      return;
    }
    let live = true;
    void commands.getManagedModelDetails(id).then((r) => {
      if (live) setDetails(r.status === "ok" ? r.data : null);
    });
    return () => {
      live = false;
    };
  }, [id, version]);
  return details?.id === id ? details : null;
};

const Facts: React.FC<{ rows: [string, React.ReactNode][] }> = ({ rows }) => (
  <dl className="grid grid-cols-[auto_1fr] gap-x-3 gap-y-1 text-xs">
    {rows.map(([label, value]) => (
      <React.Fragment key={label}>
        <dt className="text-ink-3">{label}</dt>
        <dd className="min-w-0 break-all">{value}</dd>
      </React.Fragment>
    ))}
  </dl>
);

const LicenceLink: React.FC<{ url: string }> = ({ url }) => {
  const { t } = useTranslation();
  return (
    <button
      type="button"
      onClick={() => openUrl(url)}
      className="cursor-pointer underline underline-offset-[3px]"
    >
      {t("managedModels.fullLicence")}
    </button>
  );
};

/** Shown before every download; nothing is fetched until it is accepted. */
export const LicenceDialog: React.FC = () => {
  const { t } = useTranslation();
  const request = useLicenceRequest((s) => s.request);
  const details = useManagedDetails(request?.id ?? null);
  const [agreed, setAgreed] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    setAgreed(false);
    setError(null);
  }, [request?.id]);

  const close = () => useLicenceRequest.setState({ request: null });
  const accept = async () => {
    if (!request) return;
    const result = await commands.acceptModelLicence(request.id);
    if (result.status !== "ok") {
      setError(result.error);
      return;
    }
    close();
    request.accept();
  };

  return (
    <Dialog
      open={!!request && !!details}
      onOpenChange={close}
      title={details?.name ?? ""}
      closeLabel={t("settings.models.cancel")}
      footer={
        <>
          <Button variant="secondary" size="sm" onClick={close}>
            {t("settings.models.cancel")}
          </Button>
          <Button size="sm" disabled={!agreed} onClick={accept}>
            {t("managedModels.acceptAndDownload")}
          </Button>
        </>
      }
    >
      {details && (
        <div className="space-y-3 text-sm">
          <Facts
            rows={[
              [t("managedModels.licence"), details.licence],
              [t("managedModels.runtimeLicence"), details.runtime_licence],
              [t("managedModels.permittedUse"), details.permitted_use],
              [t("managedModels.requirements"), details.requirements || "—"],
              [t("managedModels.weights"), size(details.weight_bytes)],
              ...(details.import_bytes > 0
                ? ([
                    [
                      t("managedModels.importedFiles"),
                      size(details.import_bytes),
                    ],
                  ] as [string, React.ReactNode][])
                : []),
              [
                details.runtime_measured
                  ? t("managedModels.runtime")
                  : t("managedModels.runtimeEstimate"),
                size(details.runtime_bytes),
              ],
              [
                t("managedModels.freeSpace"),
                details.free_bytes == null ? "—" : size(details.free_bytes),
              ],
              [t("managedModels.modelPath"), details.model_path],
            ]}
          />
          <LicenceLink url={details.licence_url} />
          <label className="flex items-start gap-2">
            <input
              type="checkbox"
              checked={agreed}
              onChange={(e) => setAgreed(e.target.checked)}
              className="mt-1"
            />
            <span>{t("managedModels.acknowledge")}</span>
          </label>
          {error && <p className="text-red-500">{error}</p>}
        </div>
      )}
    </Dialog>
  );
};

const ModelDetails: React.FC<{ id: string }> = ({ id }) => {
  const { t } = useTranslation();
  const downloading = useModelStore((s) => id in s.downloadingModels);
  const verifying = useModelStore((s) => id in s.verifyingModels);
  const onDisk = useModelStore(
    (s) => !!s.models.find((m) => m.id === id)?.is_downloaded,
  );
  const [version, setVersion] = useState(0);
  const [importing, setImporting] = useState(false);
  const [importError, setImportError] = useState<string | null>(null);
  const details = useManagedDetails(
    id,
    `${downloading}${verifying}${onDisk}${version}`,
  );
  if (!details) return null;

  /** Files no repository publishes are copied in from a folder the user saved. */
  const chooseImportFolder = async () => {
    const folder = await open({ directory: true, multiple: false });
    if (typeof folder !== "string") return;
    setImporting(true);
    setImportError(null);
    const result = await commands.importManagedModelFiles(id, folder);
    setImporting(false);
    if (result.status !== "ok") {
      setImportError(result.error);
      return;
    }
    setVersion((v) => v + 1);
  };

  const rows: [string, React.ReactNode][] = [
    [
      t("managedModels.status"),
      verifying
        ? t("managedModels.checking")
        : downloading
          ? t("managedModels.installing")
          : !details.installed
            ? t("managedModels.notInstalled")
            : details.verified
              ? t("managedModels.verified")
              : t("managedModels.installed"),
    ],
  ];
  rows.push(
    [t("managedModels.weights"), size(details.weight_bytes)],
    [
      details.runtime_measured
        ? t("managedModels.runtime")
        : t("managedModels.runtimeEstimate"),
      size(details.runtime_bytes),
    ],
    [
      t("managedModels.diskUse"),
      details.installed_bytes > 0 ? size(details.installed_bytes) : "—",
    ],
    [t("managedModels.modelPath"), details.model_path],
    [t("managedModels.runtimePath"), details.runtime_path],
    [t("managedModels.licence"), details.licence],
    [t("managedModels.runtimeLicence"), details.runtime_licence],
  );
  if (details.requirements) {
    rows.push([t("managedModels.requirements"), details.requirements]);
  }
  if (details.import_bytes > 0) {
    rows.push([
      t("managedModels.importedFiles"),
      details.missing_imports.length === 0
        ? `${size(details.import_bytes)} · ${t("managedModels.importDone")}`
        : size(details.import_bytes),
    ]);
  }

  return (
    <details className="ms-[40px] mb-[4px] text-xs">
      <summary className="cursor-pointer text-ink-2">
        {t("managedModels.details", { name: details.name })}
      </summary>
      <div className="mt-1 space-y-1">
        <Facts rows={rows} />
        <LicenceLink url={details.licence_url} />
        {details.missing_imports.length > 0 && (
          <div className="space-y-1">
            <p className="text-ink-3">{t("managedModels.importNeeded")}</p>
            <ul className="list-disc ps-4">
              {details.missing_imports.map((path) => (
                <li key={path} className="break-all">
                  {path}
                </li>
              ))}
            </ul>
            <div className="flex flex-wrap items-center gap-2">
              <Button
                variant="secondary"
                size="sm"
                disabled={importing}
                onClick={() => void chooseImportFolder()}
              >
                {importing
                  ? t("managedModels.importing")
                  : t("managedModels.importFiles")}
              </Button>
              {details.source_url && (
                <button
                  type="button"
                  onClick={() => openUrl(details.source_url)}
                  className="cursor-pointer underline underline-offset-[3px]"
                >
                  {t("managedModels.importSource")}
                </button>
              )}
            </div>
            {importError && <p className="text-red-500">{importError}</p>}
          </div>
        )}
        {/* A failed or cancelled install leaves files but no trash button. */}
        {!details.installed && !downloading && details.installed_bytes > 0 && (
          <div>
            <Button
              variant="secondary"
              size="sm"
              onClick={() => useModelStore.getState().deleteModel(id)}
            >
              {t("managedModels.removeFiles")}
            </Button>
          </div>
        )}
      </div>
    </details>
  );
};

/** When each install started, kept while the Models page is closed. */
const startedAt = new Map<string, number>();
export const markInstallStart = (id: string) => startedAt.set(id, Date.now());

/** Seconds since the install started, as m:ss; ticks while `running`. */
const useElapsed = (id: string, running: boolean) => {
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    if (!running) return;
    if (!startedAt.has(id)) markInstallStart(id);
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, [id, running]);
  const seconds = Math.max(
    0,
    Math.floor((now - (startedAt.get(id) ?? now)) / 1000),
  );
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
};

/** The install's progress, as a strip directly under its row. */
export const ProgressStrip: React.FC<{ id: string; weightBytes?: number }> = ({
  id,
  weightBytes,
}) => {
  const { t } = useTranslation();
  const progress = useModelStore((s) => s.downloadProgress[id]);
  const downloading = useModelStore((s) => id in s.downloadingModels);
  const verifying = useModelStore((s) => id in s.verifyingModels);
  const weights = useModelStore(
    (s) =>
      weightBytes ?? (s.models.find((m) => m.id === id)?.size_mb ?? 0) * 1e6,
  );
  const elapsed = useElapsed(id, downloading || verifying);
  if (!downloading && !verifying) return null;
  // One transfer: the model's files come first, then the runtime.
  const percent = Math.round(
    Math.min(100, Math.max(0, progress?.percentage ?? 0)),
  );
  const inRuntime = (progress?.downloaded ?? 0) > weights + 1e6;
  const label = verifying
    ? t("managedModels.checking")
    : inRuntime
      ? t("managedModels.runtimeProgress")
      : t("managedModels.modelProgress");
  // Only file downloads are measured; the runtime installer reports none.
  const speed = !verifying && !inRuntime ? progress?.bytes_per_sec : null;
  return (
    <div className="ms-[40px] me-[14px] mb-[6px] text-xs text-ink-2">
      <div className="mb-[3px] flex justify-between gap-2">
        <span>{label}</span>
        <span className="tabular-nums">{`${percent}%`}</span>
      </div>
      <div
        role="progressbar"
        aria-label={label}
        aria-valuenow={percent}
        aria-valuemin={0}
        aria-valuemax={100}
        className="h-[6px] overflow-hidden rounded-full bg-line"
      >
        <div
          className={`h-full rounded-full bg-logo-primary transition-[width] duration-500 ${verifying ? "animate-pulse" : ""}`}
          style={{ width: `${percent}%` }}
        />
      </div>
      <div className="mt-[3px] flex justify-between gap-2 tabular-nums text-ink-3">
        <span>
          {speed != null &&
            t("managedModels.speed", { value: (speed / 1e6).toFixed(1) })}
        </span>
        <span>{t("managedModels.elapsed", { time: elapsed })}</span>
      </div>
    </div>
  );
};

/** What goes under a managed model's row: progress, then closed details. */
export const ManagedExtras: React.FC<{ id: string }> = ({ id }) => {
  // Remounts the details when the storage folder changes.
  const moved = useStorageMoves((s) => s.moves);
  return (
    <>
      <ProgressStrip id={id} />
      <ModelDetails key={moved} id={id} />
    </>
  );
};

const useStorageMoves = create<{ moves: number }>(() => ({ moves: 0 }));

/** Under the managed models: where they are kept. */
export const ManagedFooter: React.FC<{ ids: string[] }> = ({ ids }) => {
  const { t } = useTranslation();
  const [error, setError] = useState<string | null>(null);
  const busy = useModelStore((s) =>
    ids.some((id) => id in s.downloadingModels),
  );

  const setFolder = async (path: string | null) => {
    const result = await commands.setManagedStorageDir(path);
    setError(result.status === "ok" ? null : result.error);
    await useModelStore.getState().loadModels();
    useStorageMoves.setState((s) => ({ moves: s.moves + 1 }));
  };

  return (
    <div>
      <div className="ms-[40px] mt-[6px] flex gap-2">
        <Button
          variant="secondary"
          size="sm"
          disabled={busy}
          onClick={async () => {
            const picked = await open({ directory: true });
            if (typeof picked === "string") await setFolder(picked);
          }}
        >
          {t("managedModels.changeFolder")}
        </Button>
        <Button
          variant="secondary"
          size="sm"
          disabled={busy}
          onClick={() => setFolder(null)}
        >
          {t("managedModels.defaultFolder")}
        </Button>
      </div>
      <p className="ms-[40px] mt-[4px] text-xs text-ink-3">
        {t("managedModels.folderNote")}
      </p>
      {error && <p className="ms-[40px] text-xs text-red-500">{error}</p>}
    </div>
  );
};

/** Advanced: the same choice, with the folder in use shown. */
export const StorageFolderSetting: React.FC = () => {
  const { t } = useTranslation();
  const models = useModelStore((s) => s.models);
  const ids = models.filter((m) => m.source === "Managed").map((m) => m.id);
  const moved = useStorageMoves((s) => s.moves);
  const details = useManagedDetails(ids[0] ?? null, String(moved));
  // A model's folder is <storage>/models/<id>.
  const folder = details?.model_path.replace(/[\/]models[\/][^\/]+$/, "");
  return (
    <div className="py-3">
      <p className="mb-1 px-4 text-sm">
        {t("managedModels.currentFolder")}{" "}
        <span className="break-all text-ink-3" dir="ltr">
          {folder}
        </span>
      </p>
      <ManagedFooter ids={ids} />
    </div>
  );
};

/** About: the licence of each managed model and of the runtime it installs. */
const COMPONENTS = [
  ["uv", "MIT OR Apache-2.0"],
  ["CPython", "PSF License Version 2"],
  ["fermion-research", "Apache-2.0"],
  [
    "PyTorch",
    "Apache-2.0, BSD-2-Clause, BSD-3-Clause, BSL-1.0, ISC, MIT, Zlib",
  ],
  ["Transformers, huggingface_hub, safetensors", "Apache-2.0"],
  ["NumPy, SciPy, SoundFile, zstandard", "BSD-3-Clause and compatible"],
  ["python-soxr", "LGPL-2.1-or-later"],
  ["constriction", "MIT OR Apache-2.0 OR BSL-1.0"],
  ["certifi, tqdm", "MPL-2.0 (tqdm also MIT)"],
  ["NVIDIA Parakeet TDT 0.6B v3 (processor, tokenizer)", "CC BY 4.0"],
  [
    "Omi Med STT v1, parakeet.cpp, Omi runtime bundle",
    "CC BY 4.0 weights; MIT code",
  ],
  ["llama.cpp (VibeVoice-ASR runtime)", "MIT"],
  ["Microsoft VibeVoice-ASR", "MIT"],
  ["Whisper large-v3 and its medical fine-tune", "Apache-2.0"],
  ["EkaCare Parrotlet encoder and projector", "Apache-2.0"],
  ["MedGemma 4B (Parrotlet decoder)", "Health AI Developer Foundations Terms"],
] as const;

const ModelLicence: React.FC<{ id: string }> = ({ id }) => {
  const { t } = useTranslation();
  const details = useManagedDetails(id);
  if (!details) return null;
  return (
    <div className="space-y-1">
      <p className="text-sm font-medium" dir="ltr">
        {details.name}
      </p>
      <Facts
        rows={[
          [t("managedModels.licence"), details.licence],
          [t("managedModels.runtimeLicence"), details.runtime_licence],
          [t("managedModels.permittedUse"), details.permitted_use],
        ]}
      />
      <span className="text-xs">
        <LicenceLink url={details.licence_url} />
      </span>
    </div>
  );
};

export const ModelLicences: React.FC = () => {
  const { t } = useTranslation();
  const models = useModelStore((s) => s.models);
  return (
    <div className="space-y-3 px-4 py-3">
      {models
        .filter((m) => m.source === "Managed")
        .map((m) => (
          <ModelLicence key={m.id} id={m.id} />
        ))}
      <p className="text-xs text-ink-3">{t("managedModels.componentsNote")}</p>
      <div dir="ltr">
        <Facts rows={COMPONENTS.map(([name, licence]) => [name, licence])} />
      </div>
    </div>
  );
};
