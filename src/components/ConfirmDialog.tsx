import React, { useState, useEffect } from "react";
import { AlertTriangle, X } from "lucide-react";

interface ConfirmDialogProps {
  open: boolean;
  title: string;
  description: string;
  confirmLabel?: string;
  danger?: boolean;
  requireTypedText?: string;
  onConfirm: () => void;
  onCancel: () => void;
}

export const ConfirmDialog: React.FC<ConfirmDialogProps> = ({
  open,
  title,
  description,
  confirmLabel = "Confirm",
  danger = false,
  requireTypedText,
  onConfirm,
  onCancel,
}) => {
  const [typed, setTyped] = useState("");

  useEffect(() => {
    if (open) setTyped("");
  }, [open]);

  if (!open) return null;

  const canConfirm = !requireTypedText || typed.trim().toUpperCase() === requireTypedText.toUpperCase();

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/45 backdrop-blur-[2px] p-4">
      <div className="win-card w-full max-w-md shadow-fluent-lg overflow-hidden animate-in fade-in zoom-in-95 duration-150">
        <div className="flex items-start justify-between gap-3 p-5 pb-3">
          <div className="flex items-center gap-3">
            <div
              className={`flex h-9 w-9 shrink-0 items-center justify-center rounded-full ${
                danger
                  ? "bg-red-500/10 text-red-600 dark:text-red-400"
                  : "bg-accent-500/10 text-accent-600 dark:text-accent-400"
              }`}
            >
              <AlertTriangle className="h-5 w-5" />
            </div>
            <h3 className="text-base font-semibold text-neutral-900 dark:text-white">{title}</h3>
          </div>
          <button
            onClick={onCancel}
            className="rounded p-1 text-neutral-400 hover:bg-black/5 dark:hover:bg-white/10"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="px-5 pb-5 text-sm text-neutral-600 dark:text-neutral-300 space-y-3">
          <p className="whitespace-pre-line leading-relaxed">{description}</p>
          {requireTypedText && (
            <div className="pt-1">
              <label className="block text-xs font-medium text-neutral-500 dark:text-neutral-400 mb-1.5">
                Type <span className="font-mono font-bold text-red-600 dark:text-red-400">{requireTypedText}</span> to confirm:
              </label>
              <input
                type="text"
                value={typed}
                onChange={(e) => setTyped(e.target.value)}
                placeholder={requireTypedText}
                className="win-input w-full font-mono"
                autoFocus
              />
            </div>
          )}
        </div>

        <div className="flex items-center justify-end gap-2 border-t border-black/5 dark:border-white/5 bg-neutral-50/70 dark:bg-black/15 px-5 py-3">
          <button onClick={onCancel} className="win-btn-secondary">
            Cancel
          </button>
          <button
            onClick={onConfirm}
            disabled={!canConfirm}
            className={danger ? "win-btn-danger" : "win-btn-primary"}
          >
            {confirmLabel}
          </button>
        </div>
      </div>
    </div>
  );
};
