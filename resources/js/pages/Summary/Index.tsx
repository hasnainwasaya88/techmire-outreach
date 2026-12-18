import { useState } from 'react';

import AppLayout from '../../layouts/AppLayout';

interface Summary {
    id: number;
    date: string;
    name: string;
    message: string;
}

interface Props {
    summaries: Summary[];
    today_so_far: string | null;
    team: Summary[] | null;
    send_time: string;
}

export default function Index({ summaries, today_so_far, team, send_time }: Props) {
    return (
        <AppLayout title="Daily summary">
            <p className="mb-6 text-sm text-slate-600">
                Every day at {send_time} a short message about your work in the app arrives here. Copy it or send it
                straight to WhatsApp.
            </p>

            {today_so_far && (
                <section className="mb-8">
                    <h2 className="mb-2 text-sm font-semibold text-slate-700">Today so far</h2>
                    <MessageCard message={today_so_far} note={`Final summary arrives at ${send_time}`} />
                </section>
            )}

            {team && team.length > 0 && (
                <section className="mb-8">
                    <h2 className="mb-2 text-sm font-semibold text-slate-700">Team, {formatDate(team[0].date)}</h2>
                    <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
                        {team.map((summary) => (
                            <MessageCard key={summary.id} message={summary.message} />
                        ))}
                    </div>
                </section>
            )}

            <section>
                <h2 className="mb-2 text-sm font-semibold text-slate-700">Your summaries</h2>
                {summaries.length === 0 ? (
                    <p className="text-sm text-slate-500">Your first summary arrives at {send_time}.</p>
                ) : (
                    <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
                        {summaries.map((summary) => (
                            <MessageCard key={summary.id} message={summary.message} />
                        ))}
                    </div>
                )}
            </section>
        </AppLayout>
    );
}

function MessageCard({ message, note }: { message: string; note?: string }) {
    const [copied, setCopied] = useState(false);

    const copy = async () => {
        await navigator.clipboard.writeText(message);
        setCopied(true);
        setTimeout(() => setCopied(false), 2000);
    };

    return (
        <div className="rounded-lg bg-white p-4 ring-1 ring-slate-200">
            <pre className="font-sans text-sm whitespace-pre-wrap text-slate-800">{message}</pre>
            {note && <p className="mt-3 text-xs text-slate-500">{note}</p>}
            <div className="mt-4 flex gap-2">
                <button
                    type="button"
                    onClick={copy}
                    className="rounded-md bg-slate-100 px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-200"
                >
                    {copied ? 'Copied' : 'Copy'}
                </button>
                <a
                    href={`https://wa.me/?text=${encodeURIComponent(message)}`}
                    target="_blank"
                    rel="noreferrer"
                    className="rounded-md bg-green-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-green-700"
                >
                    Send on WhatsApp
                </a>
            </div>
        </div>
    );
}

function formatDate(date: string) {
    return new Date(`${date}T00:00:00`).toLocaleDateString('en-GB', {
        weekday: 'short',
        day: 'numeric',
        month: 'short',
    });
}
