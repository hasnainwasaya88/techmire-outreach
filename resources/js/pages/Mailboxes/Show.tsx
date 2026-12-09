import { Form, Link } from '@inertiajs/react';

import Field from '../../components/Field';
import StatusBadge from '../../components/StatusBadge';
import AppLayout from '../../layouts/AppLayout';
import type { Domain, Mailbox, MailboxEvent, MailboxUsage, Preset } from '../../types';

interface Props {
    mailbox: Mailbox;
    preset: Preset;
    domain: Domain | null;
    events: MailboxEvent[];
    usage: MailboxUsage[];
    sentToday: number;
    sentThisMonth: number;
    canManage: boolean;
    canConnect: boolean;
}

const statusHelp: Record<string, string> = {
    pending: 'Not tested yet. Test the connection before campaigns can use this mailbox.',
    connected: 'SMTP and IMAP logins work.',
    error: 'The last connection test failed. Check the settings and test again.',
    paused: 'Paused because the provider rejected the login. Update the app password, then test the connection.',
};

function Stat({ label, value }: { label: string; value: string | number }) {
    return (
        <div className="rounded-lg bg-white p-4 ring-1 ring-slate-200">
            <div className="text-xs text-slate-500">{label}</div>
            <div className="mt-1 text-xl font-semibold">{value}</div>
        </div>
    );
}

export default function Show({
    mailbox,
    preset,
    domain,
    events,
    usage,
    sentToday,
    sentThisMonth,
    canManage,
    canConnect,
}: Props) {
    return (
        <AppLayout title={mailbox.email}>
            <div className="mb-6 flex flex-wrap items-center gap-3">
                <StatusBadge status={mailbox.status} />
                {mailbox.eligible ? (
                    <StatusBadge status="pass" label="eligible for campaigns" />
                ) : (
                    <StatusBadge status="pending" label={mailbox.is_active ? 'not eligible yet' : 'inactive'} />
                )}
                <span className="text-sm text-slate-600">{statusHelp[mailbox.status]}</span>
            </div>

            {mailbox.last_error && (
                <p className="mb-6 rounded-md bg-red-50 px-3 py-2 font-mono text-xs break-all text-red-700">
                    {mailbox.last_error}
                </p>
            )}

            <div className="mb-6 flex flex-wrap gap-3">
                {canConnect && (
                    <Form action={`/mailboxes/${mailbox.id}/connection-test`} method="post">
                        {({ processing }) => (
                            <button
                                disabled={processing}
                                className="rounded-md bg-indigo-600 px-3 py-2 text-sm font-medium text-white disabled:opacity-50"
                            >
                                {processing ? 'Testing SMTP and IMAP…' : 'Test connection'}
                            </button>
                        )}
                    </Form>
                )}
                {canManage && (
                    <>
                        <Link
                            href={`/mailboxes/${mailbox.id}/activation`}
                            method={mailbox.is_active ? 'delete' : 'post'}
                            as="button"
                            className="rounded-md bg-white px-3 py-2 text-sm font-medium ring-1 ring-slate-300"
                        >
                            {mailbox.is_active ? 'Deactivate' : 'Activate'}
                        </Link>
                        <Link
                            href={`/mailboxes/${mailbox.id}/edit`}
                            className="rounded-md bg-white px-3 py-2 text-sm font-medium ring-1 ring-slate-300"
                        >
                            Edit settings
                        </Link>
                        <Link
                            href={`/mailboxes/${mailbox.id}`}
                            method="delete"
                            as="button"
                            className="px-3 py-2 text-sm text-red-600"
                        >
                            Remove
                        </Link>
                    </>
                )}
            </div>

            <div className="mb-6 grid grid-cols-2 gap-4 lg:grid-cols-4">
                <Stat label="Sent today" value={`${sentToday} / ${mailbox.daily_limit}`} />
                <Stat label="Sent this month" value={sentThisMonth} />
                <Stat label="Gap between sends" value={`${mailbox.min_gap_seconds}s`} />
                <Stat label="Provider ceiling" value={`${preset.daily_ceiling}/day`} />
            </div>

            <div className="grid grid-cols-1 gap-6 lg:grid-cols-2">
                <section className="rounded-lg bg-white p-4 text-sm ring-1 ring-slate-200">
                    <h2 className="mb-3 font-semibold">Settings</h2>
                    <dl className="grid grid-cols-3 gap-y-2">
                        <dt className="text-slate-500">Provider</dt>
                        <dd className="col-span-2">{preset.label}</dd>
                        <dt className="text-slate-500">Display name</dt>
                        <dd className="col-span-2">{mailbox.from_name ?? '—'}</dd>
                        <dt className="text-slate-500">Reply-to</dt>
                        <dd className="col-span-2">{mailbox.reply_to ?? '—'}</dd>
                        <dt className="text-slate-500">SMTP</dt>
                        <dd className="col-span-2 font-mono text-xs">
                            {mailbox.smtp_host}:{mailbox.smtp_port} ({mailbox.smtp_security})
                        </dd>
                        <dt className="text-slate-500">IMAP</dt>
                        <dd className="col-span-2 font-mono text-xs">
                            {mailbox.imap_host}:{mailbox.imap_port} ({mailbox.imap_security})
                        </dd>
                        <dt className="text-slate-500">Passwords</dt>
                        <dd className="col-span-2">
                            SMTP {mailbox.has_smtp_password ? 'saved' : 'missing'}, IMAP{' '}
                            {mailbox.has_imap_password ? 'saved' : 'missing'} (encrypted, never shown)
                        </dd>
                        <dt className="text-slate-500">Domain</dt>
                        <dd className="col-span-2">
                            {domain ? (
                                <Link href={`/domains/${domain.id}`} className="text-indigo-600">
                                    {domain.name}
                                </Link>
                            ) : (
                                'Not registered. Add it under Domains to check SPF, DKIM and DMARC.'
                            )}
                        </dd>
                    </dl>
                </section>

                {canConnect && (
                    <Form
                        action={`/mailboxes/${mailbox.id}/test-email`}
                        method="post"
                        className="flex flex-col gap-3 rounded-lg bg-white p-4 ring-1 ring-slate-200"
                    >
                        {({ errors, processing }) => (
                            <>
                                <h2 className="font-semibold">Send a test email</h2>
                                <Field
                                    label="Send to"
                                    name="to"
                                    type="email"
                                    placeholder="you@example.com"
                                    error={errors.to}
                                />
                                <div>
                                    <button
                                        disabled={processing}
                                        className="rounded-md bg-indigo-600 px-3 py-2 text-sm font-medium text-white disabled:opacity-50"
                                    >
                                        {processing ? 'Sending…' : 'Send test email'}
                                    </button>
                                </div>
                            </>
                        )}
                    </Form>
                )}

                <section className="rounded-lg bg-white p-4 ring-1 ring-slate-200">
                    <h2 className="mb-3 font-semibold">Daily usage (last 30 days)</h2>
                    <table className="w-full text-left text-sm">
                        <thead className="text-xs text-slate-500 uppercase">
                            <tr>
                                <th className="py-1">Date</th>
                                <th className="py-1">Sent</th>
                                <th className="py-1">Bounced</th>
                            </tr>
                        </thead>
                        <tbody>
                            {usage.map((row) => (
                                <tr key={row.id} className="border-t border-slate-100">
                                    <td className="py-1">{row.date}</td>
                                    <td className="py-1">{row.sent}</td>
                                    <td className="py-1">{row.bounced}</td>
                                </tr>
                            ))}
                            {usage.length === 0 && (
                                <tr>
                                    <td colSpan={3} className="py-3 text-slate-500">
                                        Nothing sent yet.
                                    </td>
                                </tr>
                            )}
                        </tbody>
                    </table>
                </section>

                <section className="rounded-lg bg-white p-4 ring-1 ring-slate-200">
                    <h2 className="mb-3 font-semibold">History</h2>
                    <ul className="space-y-2 text-sm">
                        {events.map((event) => (
                            <li key={event.id} className="flex items-start gap-3">
                                <StatusBadge
                                    status={event.level === 'error' ? 'error' : 'pending'}
                                    label={event.kind.replace('_', ' ')}
                                />
                                <span className="min-w-0 flex-1 break-words">{event.message}</span>
                                <span className="text-xs whitespace-nowrap text-slate-400">
                                    {new Date(event.created_at).toLocaleString()}
                                </span>
                            </li>
                        ))}
                        {events.length === 0 && <li className="text-slate-500">No events yet.</li>}
                    </ul>
                </section>
            </div>
        </AppLayout>
    );
}
