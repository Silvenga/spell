import { Menu } from "@base-ui/react/menu";
import { Check, Glasses, Settings } from "lucide-react";

type SettingsButtonProps = {
  nerdMode: boolean;
  onChange: (enabled: boolean) => void;
};

export function SettingsButton({ nerdMode, onChange }: SettingsButtonProps) {
  return (
    <Menu.Root>
      <Menu.Trigger aria-label="Settings" className="icon-button data-popup-open:bg-tint">
        <Settings size={20} />
      </Menu.Trigger>
      <Menu.Portal>
        <Menu.Positioner align="end" sideOffset={6} className="z-10">
          <Menu.Popup className="border-line bg-paper shadow-surface w-48 rounded-2xl border p-1 outline-none">
            <Menu.CheckboxItem
              closeOnClick
              checked={nerdMode}
              onCheckedChange={onChange}
              className="data-highlighted:bg-tint data-highlighted:text-accent flex min-h-11 cursor-pointer items-center gap-2 rounded-xl px-3 outline-none forced-colors:data-highlighted:outline"
            >
              <Glasses size={18} />
              Nerd Mode
              <Menu.CheckboxItemIndicator className="text-accent ml-auto">
                <Check size={18} />
              </Menu.CheckboxItemIndicator>
            </Menu.CheckboxItem>
          </Menu.Popup>
        </Menu.Positioner>
      </Menu.Portal>
    </Menu.Root>
  );
}
