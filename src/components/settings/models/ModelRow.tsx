import React, { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Loader2, Lock, Trash2, X } from "lucide-react";
import { DownloadMark } from "@/components/shared/DownloadMark";
import { Radio } from "@/components/ui/Radio";
import { Button } from "@/components/ui/Button";
import { ModelTableRow } from "@/components/shared/modelTable/ModelTableRow";
import { formatModelSize } from "@/lib/utils/format";
import { useModelStore } from "@/stores/modelStore";
import { useModelsLocked } from "@/stores/transcriptionJobsStore";
import {
  cancelDownload,
  pickModel,
  useIsTarget,
  usePlace,
  type Entry,
  type Place,
} from "./modelEntries";

/** Connect the catalogue controls to speech model selection. */
export const ModelRow: React.FC<{ entry: Entry }> = ({ entry }) => {
  const place = usePlace(entry.id);
  const target = useIsTarget(entry.id);
  const locked = useModelsLocked();
  const managed = useModelStore(
    (s) => s.models.find((m) => m.id === entry.id)?.source === "Managed",
  );
  return (
    <CatalogueModelRow
      entry={entry}
      place={place}
      target={target}
      locked={locked}
      managed={managed}
      onPick={() => pickModel(entry.id)}
      onCancel={() => cancelDownload(entry.id)}
      onRemove={() => void useModelStore.getState().deleteModel(entry.id)}
    />
  );
};

/** The appearance and controls shared by the model categories. */
export const CatalogueModelRow: React.FC<{
  entry: Entry;
  place: Place | "unavailable";
  onPick?: () => void;
  onCancel?: () => void;
  onRemove?: () => void;
  locked?: boolean;
  target?: boolean;
  managed?: boolean;
  translation?: boolean;
  selectionLocked?: boolean;
}> = ({
  entry,
  place,
  onPick,
  onCancel,
  onRemove,
  locked = false,
  target = false,
  managed = false,
  translation = false,
  selectionLocked = false,
}) => {
  const { t } = useTranslation();
  const percent = useModelStore(
    (s) => s.downloadProgress[entry.id]?.percentage ?? 0,
  );
  const [asking, setAsking] = useState(false);
  // Pressed while locked: this row says why nothing happened.
  const [told, setTold] = useState(false);
  const askRef = useRef<HTMLSpanElement>(null);

  useEffect(() => {
    if (!locked) setTold(false);
  }, [locked]);

  useEffect(() => {
    if (asking) askRef.current?.querySelector("button")?.focus();
  }, [asking]);

  const onDisk = place === "active" || place === "ready" || place === "loading";
  const on = place === "active";
  // While History transcribes, the model in use can't change or go away.
  const unavailable = place === "unavailable";
  const deletable = !!onRemove && onDisk && !(locked && on);
  const inert =
    unavailable || ((locked || selectionLocked) && place === "ready");
  const size = formatModelSize(entry.sizeMb);
  const download =
    place === "downloading" || place === "checking"
      ? { state: place, percent }
      : null;

  const mark = (() => {
    switch (place) {
      case "active":
        return <Radio checked />;
      case "ready":
        return <Radio checked={false} />;
      case "loading":
        return (
          <Loader2
            className="size-[18px] animate-spin text-ink-3"
            aria-hidden="true"
          />
        );
      case "remote":
        return <DownloadMark />;
      case "unavailable":
        return <Lock className="size-[13px] text-ink-3" aria-hidden="true" />;
      default:
        return null;
    }
  })();

  // Page-only states; the table handles downloads, custom and old models.
  const line = asking ? (
    <span className="text-text">
      {t(
        on && !translation
          ? "settings.models.deleteAskActive"
          : "settings.models.deleteAsk",
        { name: entry.name, size },
      )}
    </span>
  ) : (locked && on) || (told && inert) ? (
    t("modelSelector.lockedWhileTranscribing")
  ) : download && managed ? (
    entry.description
  ) : place === "loading" ? (
    t("settings.models.loading")
  ) : place === "downloading" && target && !locked ? (
    <span className="tabular-nums">
      {t("settings.models.downloadingThenUse", {
        percent: Math.round(percent),
        total: size,
      })}
    </span>
  ) : undefined;

  // Pressing a download makes it the one to switch to when it's done.
  const act = () => {
    if (asking || on || place === "loading" || unavailable) return;
    if (selectionLocked && place === "ready") return;
    if (inert) {
      setTold(true);
      return;
    }
    onPick?.();
  };

  const slotClass =
    "grid size-[24px] cursor-pointer place-items-center rounded-[7px] text-ink-3 hover:bg-line hover:text-text focus:outline-none focus-visible:ring-1 focus-visible:ring-logo-primary";
  const slot = (() => {
    if (download) {
      const label = t("settings.models.cancelDownload", { name: entry.name });
      return (
        <button
          type="button"
          onClick={(e) => {
            e.stopPropagation();
            onCancel?.();
          }}
          title={label}
          aria-label={label}
          className={slotClass}
        >
          <X className="size-[14px]" aria-hidden="true" />
        </button>
      );
    }
    if (deletable) {
      const label = t("settings.models.deleteModel", { name: entry.name });
      return (
        <button
          type="button"
          onClick={(e) => {
            e.stopPropagation();
            setAsking(true);
          }}
          title={label}
          aria-label={label}
          className={`${slotClass} opacity-40 transition-opacity group-hover:opacity-100 focus-visible:opacity-100`}
        >
          <Trash2 className="size-[14px]" aria-hidden="true" />
        </button>
      );
    }
    // Where the trash was: the reason it's gone.
    if (locked && on)
      return <Lock className="size-[13px] text-ink-3" aria-hidden="true" />;
    return <span />;
  })();

  const ask = asking && (
    <span
      ref={askRef}
      className="col-span-2 flex items-center justify-end gap-[6px]"
    >
      <Button
        variant="secondary"
        size="sm"
        onClick={(e) => {
          e.stopPropagation();
          setAsking(false);
        }}
      >
        {t("settings.models.cancel")}
      </Button>
      <Button
        variant="danger"
        size="sm"
        onClick={(e) => {
          e.stopPropagation();
          setAsking(false);
          if (deletable) onRemove?.();
        }}
      >
        {t("common.delete")}
      </Button>
    </span>
  );

  return (
    <ModelTableRow
      entry={entry}
      selected={on}
      mark={mark}
      download={download}
      line={line}
      slot={slot}
      tail={ask || undefined}
      inert={inert}
      wrapDescription={unavailable}
      role={translation ? "checkbox" : "radio"}
      onDisk={onDisk}
      onActivate={act}
      onKeyDown={(e) => {
        // Escape closes the delete question from its buttons too.
        if (e.key === "Escape" && asking) {
          e.preventDefault();
          e.stopPropagation();
          setAsking(false);
          (e.currentTarget as HTMLElement).focus();
          return;
        }
        if (e.target !== e.currentTarget) return;
        if ((e.key === "Delete" || e.key === "Backspace") && deletable) {
          e.preventDefault();
          setAsking(true);
        }
      }}
      hint={place === "remote" ? t("settings.models.download") : undefined}
    />
  );
};
