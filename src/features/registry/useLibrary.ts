import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { ask, open } from "@tauri-apps/plugin-dialog";
import { commands, type RegistrySnapshot } from "@/bindings";
import { useSettings } from "@/hooks/useSettings";

/** The registry snapshot plus which library model, if any, dictation uses. */
export function useLibrary() {
  const { t } = useTranslation();
  const { settings, refreshSettings } = useSettings();
  const [snap, setSnap] = useState<RegistrySnapshot | null>(null);
  const [error, setError] = useState<string | null>(null);

  const reload = useCallback(async () => {
    const r = await commands.registrySnapshot();
    if (r.status === "ok") setSnap(r.data);
  }, []);

  useEffect(() => {
    reload().catch(() => {});
  }, [reload]);

  const activeId = settings?.selected_library_model ?? null;
  const autoPick = settings?.library_auto_pick ?? false;
  const active = snap?.models.find((m) => m.model.id === activeId) ?? null;

  /**
   * One step for the user: if no Python is approved yet, show which one will
   * run (found in the library, or picked by hand) and ask once.
   */
  const select = async (modelId: string) => {
    setError(null);
    const proposal = await commands.registryProposePython(modelId);
    if (proposal.status === "error") {
      setError(proposal.error);
      return;
    }
    let approve: string | null = null;
    if (proposal.data.needs_approval) {
      let path = proposal.data.candidate;
      if (path) {
        const ok = await ask(t("registry.models.confirmBody", { path }), {
          title: t("registry.models.confirmTitle"),
          kind: "warning",
        });
        if (!ok) return;
      } else {
        const picked = await open({
          directory: false,
          multiple: false,
          title: t("registry.models.pickPython"),
        });
        if (typeof picked !== "string") return;
        path = picked;
      }
      approve = path;
    }
    const r = await commands.registrySelectLibraryModel(modelId, approve);
    if (r.status === "error") setError(r.error);
    await refreshSettings();
    await reload();
  };

  const clear = async () => {
    setError(null);
    await commands.registryClearLibraryModel();
    await refreshSettings();
  };

  const setAutoPick = async (enabled: boolean) => {
    setError(null);
    const r = await commands.registrySetAutoPick(enabled);
    if (r.status === "error") setError(r.error);
    await refreshSettings();
  };

  return {
    snap,
    active,
    activeId,
    autoPick,
    error,
    select,
    clear,
    reload,
    setAutoPick,
  };
}
