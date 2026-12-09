const tones: Record<string, string> = {
    pass: 'bg-green-50 text-green-700 ring-green-200',
    connected: 'bg-green-50 text-green-700 ring-green-200',
    warn: 'bg-amber-50 text-amber-700 ring-amber-200',
    pending: 'bg-slate-100 text-slate-600 ring-slate-200',
    fail: 'bg-red-50 text-red-700 ring-red-200',
    error: 'bg-red-50 text-red-700 ring-red-200',
    paused: 'bg-red-50 text-red-700 ring-red-200',
};

export default function StatusBadge({ status, label }: { status: string; label?: string }) {
    return (
        <span
            className={`inline-flex shrink-0 items-center rounded-full whitespace-nowrap px-2 py-0.5 text-xs font-medium ring-1 ${tones[status] ?? tones.pending}`}
        >
            {label ?? status}
        </span>
    );
}
