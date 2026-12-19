import { Popover } from "@base-ui/react/popover";
import { CircleAlert, CircleCheck, CircleHelp, CloudOff, Download, Search, X } from "lucide-react";
import { useSyncExternalStore } from "react";
import { type OfflineStatus, reopeningStatus } from "./offline-status";

const OFFLINE = {
  checking: {
    icon: Search,
    label: "Checking offline access",
    detail: "Spell is checking the files saved on this device.",
  },
  preparing: {
    icon: Download,
    label: "Preparing offline access",
    detail:
      "You can type while Spell prepares in the background. Keep this tab or app open until it's ready.",
  },
  ready: {
    icon: CircleCheck,
    label: "Ready offline",
    detail: "You can close Spell and reopen it without an internet connection.",
  },
  missing: {
    icon: CircleAlert,
    label: "Offline files missing",
    detail: "You may need an internet connection to reopen Spell.",
  },
  failed: {
    icon: CircleAlert,
    label: "Offline setup failed",
    detail: "Spell couldn't finish saving files. Try opening Spell online again.",
  },
  unknown: {
    icon: CircleHelp,
    label: "Offline access uncertain",
    detail: "Spell couldn't check the saved files. You may need a connection to reopen Spell.",
  },
  unsupported: {
    icon: CloudOff,
    label: "Offline access unavailable",
    detail: "This browser can't save Spell for offline use here.",
  },
};

const UPDATES = {
  preparing: {
    label: "Preparing an update",
    detail:
      "You can keep typing while Spell updates in the background. Closing Spell may interrupt it.",
  },
  ready: {
    label: "Update ready",
    detail: "The update takes effect after you close all Spell tabs and app windows.",
  },
  failed: {
    label: "Update interrupted",
    detail: "The update didn't finish. This version will stay in use.",
  },
  checking: {
    label: "Checking update files",
    detail: "Wait for the check to finish before closing Spell.",
  },
  missing: {
    label: "Update files missing",
    detail:
      "The update takes effect after all Spell tabs and app windows close. Reopen Spell online.",
  },
  unknown: {
    label: "Couldn't verify the update",
    detail:
      "The update takes effect after all Spell tabs and app windows close. You may need a connection to reopen Spell.",
  },
};

export function OfflineButton({ status }: { status: OfflineStatus }) {
  const snapshot = useSyncExternalStore(status.subscribe, status.getSnapshot);
  const reopening = reopeningStatus(snapshot);
  const { icon: Icon, label } = OFFLINE[reopening];
  const current = OFFLINE[snapshot.current];
  const update = snapshot.update === "none" ? null : UPDATES[snapshot.update];
  const currentOnly =
    snapshot.current === "ready" && (reopening !== "ready" || snapshot.update === "preparing");

  return (
    <Popover.Root
      onOpenChange={(open) => {
        if (open) {
          void status.refresh();
        }
      }}
    >
      <Popover.Trigger
        aria-label={`${label}. Offline access and updates`}
        className="text-muted hover:bg-tint hover:text-accent data-popup-open:bg-tint data-popup-open:text-accent flex min-h-11 items-center gap-1.5 rounded-full px-2.5 text-sm font-medium motion-safe:transition-colors"
      >
        <Icon size={20} className="shrink-0" />
        {label}
      </Popover.Trigger>
      <Popover.Portal>
        {/* Center over the footer, including the 44px source link. */}
        <Popover.Positioner
          side="top"
          sideOffset={4}
          alignOffset={22}
          collisionPadding={16}
          className="z-10"
        >
          <Popover.Popup className="border-line bg-paper shadow-surface max-h-(--available-height) w-[min(20rem,calc(100vw-2rem))] overflow-y-auto rounded-2xl border px-4 pt-1 pb-4 text-sm">
            <div className="flex items-center justify-between gap-2">
              <Popover.Title className="text-lg font-semibold">Offline access</Popover.Title>
              <Popover.Close aria-label="Close" className="icon-button -mr-2 shrink-0">
                <X size={18} />
              </Popover.Close>
            </div>
            <div className="font-semibold">
              {currentOnly ? "Current version saved" : current.label}
            </div>
            <p className="text-muted mt-1">
              {currentOnly ? "You can keep using this version offline." : current.detail}
            </p>
            {update && (
              <div className="border-line mt-3 border-t pt-3">
                <div className="font-semibold">{update.label}</div>
                <p className="text-muted mt-1">{update.detail}</p>
              </div>
            )}
          </Popover.Popup>
        </Popover.Positioner>
      </Popover.Portal>
    </Popover.Root>
  );
}
