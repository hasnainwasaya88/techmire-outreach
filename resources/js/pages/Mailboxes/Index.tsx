import { Link } from '@inertiajs/react';

import StatusBadge from '../../components/StatusBadge';
import AppLayout from '../../layouts/AppLayout';
import type { Mailbox } from '../../types';

const providerLabels: Record<string, string> = {
    google: 'Google Workspace',
    microsoft: 'Microsoft 365',
    zoho: 'Zoho',
    custom: 'Custom',
};

export default function Index({ mailboxes, canCreate }: { mailboxes: Mailbox[]; canCreate: boolean }) {
    return (
        <AppLayout title="Mailboxes">
            {canCreate && (
                <div className="mb-6">
                    <Link
                        href="/mailboxes/create"
                        className="rounded-md bg-indigo-600 px-4 py-2 text-sm font-medium text-white"
                    >
                        Connect mailbox
                    </Link>
                </div>
            )}
            <table className="w-full overflow-hidden rounded-lg bg-white text-left text-sm ring-1 ring-slate-200">
                <thead className="bg-slate-50 text-xs text-slate-500 uppercase">
                    <tr>
                        <th className="px-4 py-2">Mailbox</th>
                        <th className="px-4 py-2">Provider</th>
                        <th className="px-4 py-2">Status</th>
                        <th className="px-4 py-2">Campaigns</th>
                        <th className="px-4 py-2">Sent today</th>
                    </tr>
                </thead>
                <tbody>
                    {mailboxes.map((mailbox) => (
                        <tr key={mailbox.id} className="border-t border-slate-100">
                            <td className="px-4 py-2">
                                <Link href={`/mailboxes/${mailbox.id}`} className="text-indigo-600">
                                    {mailbox.email}
                                </Link>
                                {mailbox.from_name && <div className="text-xs text-slate-500">{mailbox.from_name}</div>}
                            </td>
                            <td className="px-4 py-2">{providerLabels[mailbox.provider]}</td>
                            <td className="px-4 py-2">
                                <StatusBadge status={mailbox.status} />
                            </td>
                            <td className="px-4 py-2">
                                {mailbox.eligible ? (
                                    <StatusBadge status="pass" label="eligible" />
                                ) : (
                                    <StatusBadge
                                        status="pending"
                                        label={mailbox.is_active ? 'not ready' : 'inactive'}
                                    />
                                )}
                            </td>
                            <td className="px-4 py-2">
                                {mailbox.sent_today ?? 0} / {mailbox.daily_limit}
                            </td>
                        </tr>
                    ))}
                    {mailboxes.length === 0 && (
                        <tr>
                            <td colSpan={5} className="px-4 py-6 text-center text-slate-500">
                                No mailboxes yet. Connect a Google Workspace, Microsoft 365, Zoho or custom SMTP/IMAP
                                mailbox.
                            </td>
                        </tr>
                    )}
                </tbody>
            </table>
        </AppLayout>
    );
}
