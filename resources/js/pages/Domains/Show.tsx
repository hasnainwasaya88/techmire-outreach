import { Form, Link } from '@inertiajs/react';

import Field from '../../components/Field';
import StatusBadge from '../../components/StatusBadge';
import AppLayout from '../../layouts/AppLayout';
import type { Domain, Mailbox, RecordStatus } from '../../types';

interface Props {
    domain: Domain;
    mailboxes: Mailbox[];
    mailboxLimitTotal: number;
    canManage: boolean;
}

export default function Show({ domain, mailboxes, mailboxLimitTotal, canManage }: Props) {
    const records: { label: string; host: string; status: RecordStatus; value: string | null }[] = [
        { label: 'SPF', host: domain.name, status: domain.spf_status, value: domain.spf_record },
        {
            label: 'DKIM',
            host: `${domain.dkim_selector}._domainkey.${domain.name}`,
            status: domain.dkim_status,
            value: domain.dkim_record,
        },
        { label: 'DMARC', host: `_dmarc.${domain.name}`, status: domain.dmarc_status, value: domain.dmarc_record },
        {
            label: 'MX',
            host: domain.name,
            status: domain.mx_status,
            value: domain.mx_records?.map((mx) => `${mx.preference} ${mx.exchange}`).join(', ') || null,
        },
    ];

    return (
        <AppLayout title={domain.name}>
            <div className="mb-6 flex flex-wrap items-center gap-3 text-sm text-slate-600">
                {domain.verified_at ? (
                    <StatusBadge status="pass" label="Ready to send" />
                ) : (
                    <StatusBadge
                        status={domain.checked_at ? 'fail' : 'pending'}
                        label={domain.checked_at ? 'Needs fixes' : 'Not checked yet'}
                    />
                )}
                <span>Last checked: {domain.checked_at ? new Date(domain.checked_at).toLocaleString() : 'never'}</span>
                {canManage && (
                    <Form action={`/domains/${domain.id}/checks`} method="post">
                        {({ processing }) => (
                            <button
                                disabled={processing}
                                className="rounded-md bg-indigo-600 px-3 py-1.5 text-sm font-medium text-white disabled:opacity-50"
                            >
                                {processing ? 'Checking DNS…' : 'Re-check DNS'}
                            </button>
                        )}
                    </Form>
                )}
            </div>

            <section className="mb-6 overflow-hidden rounded-lg bg-white ring-1 ring-slate-200">
                <table className="w-full text-left text-sm">
                    <thead className="bg-slate-50 text-xs text-slate-500 uppercase">
                        <tr>
                            <th className="px-4 py-2">Record</th>
                            <th className="px-4 py-2">Host</th>
                            <th className="px-4 py-2">Status</th>
                            <th className="px-4 py-2">Found</th>
                        </tr>
                    </thead>
                    <tbody>
                        {records.map((record) => (
                            <tr key={record.label} className="border-t border-slate-100 align-top">
                                <td className="px-4 py-2 font-medium">{record.label}</td>
                                <td className="px-4 py-2 font-mono text-xs">{record.host}</td>
                                <td className="px-4 py-2">
                                    <StatusBadge status={record.status} />
                                </td>
                                <td className="px-4 py-2 font-mono text-xs break-all text-slate-600">
                                    {record.value ?? '—'}
                                </td>
                            </tr>
                        ))}
                    </tbody>
                </table>
            </section>

            {domain.recommendations && domain.recommendations.length > 0 && (
                <section className="mb-6 rounded-lg bg-white p-4 ring-1 ring-slate-200">
                    <h2 className="mb-3 font-semibold">What to fix</h2>
                    <ul className="space-y-2 text-sm">
                        {domain.recommendations.map((recommendation) => (
                            <li key={recommendation.record} className="flex items-start gap-3">
                                <StatusBadge status={recommendation.status} label={recommendation.record} />
                                <span>{recommendation.message}</span>
                            </li>
                        ))}
                    </ul>
                </section>
            )}

            <div className="grid grid-cols-1 gap-6 lg:grid-cols-2">
                <section className="rounded-lg bg-white p-4 ring-1 ring-slate-200">
                    <h2 className="mb-3 font-semibold">Mailboxes on this domain</h2>
                    {mailboxLimitTotal > domain.daily_limit && (
                        <p className="mb-3 rounded-md bg-amber-50 px-3 py-2 text-sm text-amber-700">
                            These mailboxes may send {mailboxLimitTotal} a day in total, above this domain's limit of{' '}
                            {domain.daily_limit}. Campaigns will stop at the domain limit.
                        </p>
                    )}
                    <ul className="divide-y divide-slate-100 text-sm">
                        {mailboxes.map((mailbox) => (
                            <li key={mailbox.id} className="flex items-center justify-between py-2">
                                <Link href={`/mailboxes/${mailbox.id}`} className="text-indigo-600">
                                    {mailbox.email}
                                </Link>
                                <span className="flex items-center gap-2 text-slate-500">
                                    {mailbox.daily_limit}/day <StatusBadge status={mailbox.status} />
                                </span>
                            </li>
                        ))}
                        {mailboxes.length === 0 && (
                            <li className="py-2 text-slate-500">
                                No mailboxes yet. Mailboxes with an @{domain.name} address are linked automatically.
                            </li>
                        )}
                    </ul>
                </section>

                {canManage && (
                    <Form
                        action={`/domains/${domain.id}`}
                        method="put"
                        className="grid grid-cols-1 gap-4 rounded-lg bg-white p-4 ring-1 ring-slate-200"
                    >
                        {({ errors, processing }) => (
                            <>
                                <h2 className="font-semibold">Settings</h2>
                                <Field
                                    label="DKIM selector"
                                    name="dkim_selector"
                                    defaultValue={domain.dkim_selector}
                                    hint="Google Workspace uses “google”; Microsoft 365 uses “selector1”; Zoho shows yours in its DKIM settings."
                                    error={errors.dkim_selector}
                                />
                                <Field
                                    label="Daily limit across all mailboxes"
                                    name="daily_limit"
                                    type="number"
                                    min={1}
                                    defaultValue={domain.daily_limit}
                                    error={errors.daily_limit}
                                />
                                <div className="flex items-center gap-3">
                                    <button
                                        disabled={processing}
                                        className="rounded-md bg-indigo-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50"
                                    >
                                        Save
                                    </button>
                                    <Link
                                        href={`/domains/${domain.id}`}
                                        method="delete"
                                        as="button"
                                        className="text-sm text-red-600"
                                    >
                                        Remove domain
                                    </Link>
                                </div>
                            </>
                        )}
                    </Form>
                )}
            </div>
        </AppLayout>
    );
}
