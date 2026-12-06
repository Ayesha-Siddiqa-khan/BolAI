import React, { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { open } from "@tauri-apps/plugin-dialog";
import { commands, type RegistrySnapshot } from "@/bindings";
import { SettingsGroup } from "@/components/ui/SettingsGroup";
import { Button } from "@/components/ui/Button";

/**
 * Model library and runtimes. Read-only discovery: BOL AI lists folders you
 * point it at and never copies, moves or runs anything inside them.
 * Statuses mean "compatible on paper"; nothing is "supported" until a test
 * inference has succeeded.
 */
export const RegistrySettings: React.FC = () => {
  const { t } = useTranslation();
  const [snap, setSnap] = useState<RegistrySnapshot | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const refresh = useCallback(async () => {
    const r = await commands.registrySnapshot();
    if (r.status === "ok") setSnap(r.data);
    else setError(r.error);
  }, []);

  useEffect(() => {
    refresh().catch((e) => setError(String(e)));
  }, [refresh]);

  const addRoot = async () => {
    const picked = await open({ directory: true, multiple: false });
    if (typeof picked !== "string") return;
    setBusy(true);
    setError(null);
    const r = await commands.registryScanRoot(picked);
    if (r.status === "ok") setSnap(r.data);
    else setError(r.error);
    setBusy(false);
  };

  const approve = async (runtimeId: string) => {
    const picked = await open({ directory: false, multiple: false });
    if (typeof picked !== "string") return;
    const r = await commands.registryApproveRuntime(runtimeId, picked);
    if (r.status === "ok") setSnap(r.data);
    else setError(r.error);
  };

  return (
    <div className="max-w-3xl w-full mx-auto space-y-6">
      <SettingsGroup title={t("registry.library.title")}>
        <div className="p-4 space-y-3">
          <p className="text-sm text-ink-3">
            {t("registry.library.description")}
          </p>
          <Button variant="primary" size="md" onClick={addRoot} disabled={busy}>
            {t("registry.library.addFolder")}
          </Button>
          {error && <p className="text-sm text-red-500">{error}</p>}
          {snap?.models.length === 0 && (
            <p className="text-sm text-ink-3">{t("registry.library.empty")}</p>
          )}
          <ul className="space-y-2">
            {snap?.models.map((m) => (
              <li key={m.model.id} className="text-sm">
                <span className="font-medium">{m.model.name}</span>{" "}
                <span className="text-ink-3">
                  {t(`registry.task.${m.model.task}`)} ·{" "}
                  {t(`registry.format.${m.model.format}`)}
                  {m.model.architecture
                    ? ` · ${m.model.architecture}`
                    : ""} · {t(`registry.modelStatus.${m.status}`)}
                </span>
              </li>
            ))}
          </ul>
        </div>
      </SettingsGroup>

      <SettingsGroup title={t("registry.runtimes.title")}>
        <div className="p-4 space-y-3">
          <p className="text-sm text-ink-3">
            {t("registry.runtimes.description")}
          </p>
          <ul className="space-y-2">
            {snap?.runtimes.map((r) => (
              <li
                key={r.runtime.id}
                className="flex items-center justify-between gap-3 text-sm"
              >
                <span>
                  <span className="font-medium">{r.runtime.name}</span>{" "}
                  <span className="text-ink-3">
                    {t(`registry.runtimeStatus.${r.status}`)}
                  </span>
                </span>
                {r.runtime.kind !== "transcribe_cpp" && (
                  <Button
                    variant="secondary"
                    size="sm"
                    onClick={() => approve(r.runtime.id)}
                  >
                    {t("registry.runtimes.approve")}
                  </Button>
                )}
              </li>
            ))}
          </ul>
        </div>
      </SettingsGroup>
    </div>
  );
};

export default RegistrySettings;
