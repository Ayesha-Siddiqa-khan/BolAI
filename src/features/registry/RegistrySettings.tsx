import React, { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { ask, open } from "@tauri-apps/plugin-dialog";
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
  const [text, setText] = useState("");
  const [speaking, setSpeaking] = useState(false);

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

  // Canonical Windows paths carry a "\\?\" prefix nobody needs to see.
  const shown = (path: string) => path.replace(/^\\\\\?\\/, "");

  const removeRoot = async (root: string) => {
    const yes = await ask(
      `${t("registry.library.removeBody")}\n\n${shown(root)}`,
      { title: t("registry.library.removeTitle") },
    );
    if (!yes) return;
    setError(null);
    const r = await commands.registryRemoveRoot(root);
    if (r.status === "ok") setSnap(r.data);
    else setError(r.error);
  };

  const approve = async (runtimeId: string) => {
    const picked = await open({ directory: false, multiple: false });
    if (typeof picked !== "string") return;
    const r = await commands.registryApproveRuntime(runtimeId, picked);
    if (r.status === "ok") setSnap(r.data);
    else setError(r.error);
  };

  // One step: find ready Python environments, show them, approve on one yes.
  const setupDetected = async () => {
    setError(null);
    const d = await commands.registryDetectRuntimes();
    if (d.status !== "ok") {
      setError(d.error);
      return;
    }
    const todo = d.data.filter((x) => x.candidate);
    if (todo.length === 0) {
      setError(
        d.data.some((x) => x.approved)
          ? t("registry.runtimes.alreadySetUp")
          : t("registry.runtimes.nothingDetected"),
      );
      return;
    }
    const list = todo.map((x) => `${x.name}\n${x.candidate}`).join("\n\n");
    const yes = await ask(`${t("registry.runtimes.setupBody")}\n\n${list}`, {
      title: t("registry.runtimes.setupTitle"),
      kind: "warning",
    });
    if (!yes) return;
    const r = await commands.registryApproveDetected();
    if (r.status === "ok") setSnap(r.data);
    else setError(r.error);
  };

  const ttsModels =
    snap?.models.filter(
      (m) =>
        m.model.task === "text_to_speech" &&
        m.model.architecture === "omnivoice" &&
        m.model.format === "safetensors",
    ) ?? [];

  const speak = async (modelId: string) => {
    setSpeaking(true);
    setError(null);
    const r = await commands.registrySpeak(modelId, text, null);
    if (r.status !== "ok") setError(r.error);
    setSpeaking(false);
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
          {snap?.roots.map((root) => (
            <div
              key={root}
              className="flex items-center justify-between gap-3 rounded-md border border-line p-2 text-sm"
            >
              <span className="min-w-0 break-all" dir="ltr">
                {shown(root)}
              </span>
              <Button
                variant="secondary"
                size="sm"
                disabled={busy}
                onClick={() => removeRoot(root)}
              >
                {t("registry.library.remove")}
              </Button>
            </div>
          ))}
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

      {ttsModels.length > 0 && (
        <SettingsGroup title={t("registry.tts.title")}>
          <div className="p-4 space-y-3">
            <p className="text-sm text-ink-3">
              {t("registry.tts.description")}
            </p>
            <textarea
              className="w-full rounded-md border border-line bg-transparent p-2 text-sm"
              rows={3}
              dir="auto"
              value={text}
              onChange={(e) => setText(e.target.value)}
            />
            {ttsModels.map((m) => (
              <Button
                key={m.model.id}
                variant="secondary"
                size="md"
                disabled={speaking || text.trim() === ""}
                onClick={() => speak(m.model.id)}
              >
                {speaking
                  ? t("registry.tts.speaking")
                  : t("registry.tts.speak", { name: m.model.name })}
              </Button>
            ))}
          </div>
        </SettingsGroup>
      )}

      <SettingsGroup title={t("registry.runtimes.title")}>
        <div className="p-4 space-y-3">
          <p className="text-sm text-ink-3">
            {t("registry.runtimes.description")}
          </p>
          <Button variant="primary" size="md" onClick={setupDetected}>
            {t("registry.runtimes.setup")}
          </Button>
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
