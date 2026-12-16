import { Tooltip } from "@base-ui/react/tooltip";
import { memo, useId, useState } from "react";

type HintProps = {
  children: string;
  text: string;
};

export const Hint = memo(function Hint({ children, text }: HintProps) {
  const [open, setOpen] = useState(false);
  const id = useId();

  return (
    <Tooltip.Root open={open} onOpenChange={setOpen}>
      <Tooltip.Trigger
        aria-describedby={open ? id : undefined}
        delay={250}
        closeOnClick={false}
        onClick={() => setOpen(true)}
        className="hover:text-accent data-popup-open:text-accent decoration-muted/50 cursor-help [text-align:inherit] [text-transform:inherit] underline decoration-dotted underline-offset-4"
      >
        {children}
      </Tooltip.Trigger>
      <Tooltip.Portal>
        <Tooltip.Positioner sideOffset={8} collisionPadding={12} className="z-20">
          <Tooltip.Popup
            id={id}
            role="tooltip"
            className="bg-ink text-paper shadow-surface max-w-[min(19rem,calc(100vw-1.5rem))] rounded-xl px-3 py-2 text-sm leading-relaxed wrap-anywhere select-text"
          >
            {text}
          </Tooltip.Popup>
        </Tooltip.Positioner>
      </Tooltip.Portal>
    </Tooltip.Root>
  );
});
