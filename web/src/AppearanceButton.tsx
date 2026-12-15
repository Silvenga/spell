import { Menu } from "@base-ui/react/menu";
import { Check, Monitor, Moon, Sun } from "lucide-react";
import { useState } from "react";

const APPEARANCES = [
  { value: "system", label: "System", icon: Monitor },
  { value: "light", label: "Light", icon: Sun },
  { value: "dark", label: "Dark", icon: Moon },
];

export function AppearanceButton() {
  const [appearance, setAppearance] = useState(
    document.documentElement.dataset.appearance ?? "system",
  );

  function handleChange(value: string) {
    setAppearance(value);
    document.documentElement.dataset.appearance = value;
    try {
      localStorage.setItem("appearance", value);
    } catch {
      // Keep the choice for this page when storage is unavailable.
    }
  }

  return (
    <Menu.Root>
      <Menu.Trigger aria-label="Appearance" className="icon-button data-popup-open:bg-tint">
        <Moon size={20} className="dark:hidden" />
        <Sun size={20} className="hidden dark:block" />
      </Menu.Trigger>
      <Menu.Portal>
        <Menu.Positioner align="end" sideOffset={6} className="z-10">
          <Menu.Popup className="border-line bg-paper shadow-surface w-40 rounded-2xl border p-1 outline-none">
            <Menu.RadioGroup value={appearance} onValueChange={handleChange}>
              {APPEARANCES.map(({ value, label, icon: Icon }) => (
                <Menu.RadioItem
                  key={value}
                  value={value}
                  className="data-highlighted:bg-tint data-highlighted:text-accent flex min-h-11 cursor-pointer items-center gap-2 rounded-xl px-3 outline-none forced-colors:data-highlighted:outline"
                >
                  <Icon size={18} />
                  {label}
                  <Menu.RadioItemIndicator className="text-accent ml-auto">
                    <Check size={18} />
                  </Menu.RadioItemIndicator>
                </Menu.RadioItem>
              ))}
            </Menu.RadioGroup>
          </Menu.Popup>
        </Menu.Positioner>
      </Menu.Portal>
    </Menu.Root>
  );
}
