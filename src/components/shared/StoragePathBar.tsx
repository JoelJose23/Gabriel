import type { FC } from 'react';
import { useState, useEffect } from 'react';
import { FolderOpen, Check, Edit3, RotateCcw } from 'lucide-react';

interface StoragePathBarProps {
  label: string;
  currentPath: string;
  onSavePath: (newPath: string) => Promise<void>;
}

export const StoragePathBar: FC<StoragePathBarProps> = ({
  label,
  currentPath,
  onSavePath,
}) => {
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState(currentPath);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    setDraft(currentPath);
  }, [currentPath]);

  const handleCommit = async () => {
    const trimmed = draft.trim();
    if (!trimmed || trimmed === currentPath) {
      setEditing(false);
      return;
    }
    setSaving(true);
    try {
      await onSavePath(trimmed);
      setEditing(false);
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="flex items-center gap-2 px-3 py-1.5 rounded-xl bg-[var(--color-hover)] border border-[var(--color-border)] text-xs">
      <FolderOpen size={14} className="text-primary shrink-0" />
      <span className="text-text-secondary font-semibold shrink-0">{label}:</span>

      {editing ? (
        <div className="flex items-center gap-1.5 flex-1 min-w-[220px]">
          <input
            type="text"
            value={draft}
            onChange={(e) => setDraft(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter') void handleCommit();
              if (e.key === 'Escape') {
                setDraft(currentPath);
                setEditing(false);
              }
            }}
            className="flex-1 bg-transparent border-b border-primary/50 outline-none font-mono text-[11px] text-text-primary px-1"
            autoFocus
            disabled={saving}
          />
          <button
            onClick={() => void handleCommit()}
            disabled={saving}
            className="p-1 rounded-lg bg-primary text-white hover:opacity-90 cursor-pointer"
            title="Save folder path"
          >
            <Check size={12} />
          </button>
          <button
            onClick={() => {
              setDraft(currentPath);
              setEditing(false);
            }}
            className="p-1 rounded-lg text-text-secondary hover:text-text-primary cursor-pointer"
            title="Cancel"
          >
            <RotateCcw size={12} />
          </button>
        </div>
      ) : (
        <div className="flex items-center gap-2 min-w-0">
          <span
            className="font-mono text-[11px] text-text-primary truncate max-w-[260px]"
            title={currentPath}
          >
            {currentPath || 'Loading…'}
          </span>
          <button
            onClick={() => setEditing(true)}
            className="p-1 rounded-lg text-text-secondary hover:text-text-primary hover:bg-[var(--color-active)] transition-colors cursor-pointer shrink-0"
            title="Change storage folder"
          >
            <Edit3 size={12} />
          </button>
        </div>
      )}
    </div>
  );
};
