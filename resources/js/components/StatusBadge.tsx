const tones: Record<string, string> = {
    pass: 'bg-green-50 text-green-700 ring-green-200',
    connected: 'bg-green-50 text-green-700 ring-green-200',
    warn: 'bg-amber-50 text-amber-700 ring-amber-200',
    pending: 'bg-slate-100 text-slate-600 ring-slate-200',
    fail: 'bg-red-50 text-red-700 ring-red-200',
    error: 'bg-red-50 text-red-700 ring-red-200',
    paused: 'bg-red-50 text-red-700 ring-red-200',
    active: 'bg-green-50 text-green-700 ring-green-200',
    valid: 'bg-green-50 text-green-700 ring-green-200',
    completed: 'bg-green-50 text-green-700 ring-green-200',
    create: 'bg-green-50 text-green-700 ring-green-200',
    risky: 'bg-amber-50 text-amber-700 ring-amber-200',
    update: 'bg-amber-50 text-amber-700 ring-amber-200',
    previewed: 'bg-amber-50 text-amber-700 ring-amber-200',
    invalid: 'bg-red-50 text-red-700 ring-red-200',
    unsubscribed: 'bg-red-50 text-red-700 ring-red-200',
    bounced: 'bg-red-50 text-red-700 ring-red-200',
    do_not_contact: 'bg-red-50 text-red-700 ring-red-200',
    suppressed: 'bg-red-50 text-red-700 ring-red-200',
    sent: 'bg-green-50 text-green-700 ring-green-200',
    replied: 'bg-indigo-50 text-indigo-700 ring-indigo-200',
    scheduled: 'bg-slate-100 text-slate-600 ring-slate-200',
    held: 'bg-amber-50 text-amber-700 ring-amber-200',
    retrying: 'bg-amber-50 text-amber-700 ring-amber-200',
    failed: 'bg-red-50 text-red-700 ring-red-200',
    stopped: 'bg-red-50 text-red-700 ring-red-200',
    removed: 'bg-slate-100 text-slate-600 ring-slate-200',
    cancelled: 'bg-slate-100 text-slate-600 ring-slate-200',
    draft: 'bg-slate-100 text-slate-600 ring-slate-200',
};

export default function StatusBadge({ status, label }: { status: string; label?: string }) {
    return (
        <span
            className={`inline-flex shrink-0 items-center rounded-full whitespace-nowrap px-2 py-0.5 text-xs font-medium ring-1 ${tones[status] ?? tones.pending}`}
        >
            {label ?? status.replaceAll('_', ' ')}
        </span>
    );
}
