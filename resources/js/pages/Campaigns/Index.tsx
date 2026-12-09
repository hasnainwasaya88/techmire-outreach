import { Form, Link, router } from '@inertiajs/react';

import Field from '../../components/Field';
import StatusBadge from '../../components/StatusBadge';
import AppLayout from '../../layouts/AppLayout';

interface Member {
    id: number;
    name: string;
    email: string;
}

interface Row {
    id: number;
    name: string;
    status: string;
    owner_name: string | null;
    reviewed_at: string | null;
    enrolled: number;
    sent: number;
    replied: number;
    launched_at: string | null;
}

interface Props {
    campaigns: Row[];
    members: Member[];
    canCreate: boolean;
    canStopAll: boolean;
    sendingPausedAt: string | null;
}

export default function Index({ campaigns, members, canCreate, canStopAll, sendingPausedAt }: Props) {
    function emergencyStop() {
        if (confirm('Stop ALL sending from every campaign and mailbox until you resume?')) {
            router.post('/sending-pause');
        }
    }

    return (
        <AppLayout title="Campaigns">
            {sendingPausedAt && (
                <div className="mb-4 flex items-center justify-between rounded-md bg-red-50 px-4 py-3 text-sm text-red-800 ring-1 ring-red-200">
                    <span>
                        <strong>Emergency stop is on.</strong> No campaign sends until it's lifted.
                    </span>
                    {canStopAll && (
                        <button
                            onClick={() => router.delete('/sending-pause')}
                            className="rounded-md bg-white px-3 py-1 font-medium ring-1 ring-red-300"
                        >
                            Resume sending
                        </button>
                    )}
                </div>
            )}

            <div className="mb-6 flex flex-wrap items-end gap-4">
                {canCreate && (
                    <Form
                        action="/campaigns"
                        method="post"
                        className="flex flex-1 flex-wrap items-end gap-3 rounded-lg bg-white p-4 ring-1 ring-slate-200"
                    >
                        {({ errors, processing }) => (
                            <>
                                <div className="min-w-64 flex-1">
                                    <Field label="New campaign name" name="name" error={errors.name} />
                                </div>
                                <label className="flex flex-col gap-1 text-sm">
                                    <span className="font-medium text-slate-700">Owner (checks it before launch)</span>
                                    <select
                                        name="owner_id"
                                        className="rounded-md border border-slate-300 px-3 py-2"
                                        defaultValue=""
                                    >
                                        <option value="">Me</option>
                                        {members.map((member) => (
                                            <option key={member.id} value={member.id}>
                                                {member.name}
                                            </option>
                                        ))}
                                    </select>
                                    {errors.owner_id && <span className="text-xs text-red-600">{errors.owner_id}</span>}
                                </label>
                                <button
                                    disabled={processing}
                                    className="rounded-md bg-indigo-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50"
                                >
                                    Create campaign
                                </button>
                            </>
                        )}
                    </Form>
                )}
                {canStopAll && !sendingPausedAt && (
                    <button
                        onClick={emergencyStop}
                        className="rounded-md bg-red-600 px-4 py-2 text-sm font-medium text-white"
                        title="Stops every campaign from sending, immediately"
                    >
                        Emergency stop
                    </button>
                )}
            </div>

            <table className="w-full overflow-hidden rounded-lg bg-white text-left text-sm ring-1 ring-slate-200">
                <thead className="bg-slate-50 text-xs text-slate-500 uppercase">
                    <tr>
                        <th className="px-4 py-2">Campaign</th>
                        <th className="px-4 py-2">Status</th>
                        <th className="px-4 py-2">Owner</th>
                        <th className="px-4 py-2">Reviewed</th>
                        <th className="px-4 py-2 text-right">Contacts</th>
                        <th className="px-4 py-2 text-right">Sent</th>
                        <th className="px-4 py-2 text-right">Replied</th>
                    </tr>
                </thead>
                <tbody>
                    {campaigns.map((campaign) => (
                        <tr key={campaign.id} className="border-t border-slate-100">
                            <td className="px-4 py-2">
                                <Link href={`/campaigns/${campaign.id}`} className="font-medium text-indigo-600">
                                    {campaign.name}
                                </Link>
                            </td>
                            <td className="px-4 py-2">
                                <StatusBadge status={campaign.status} />
                            </td>
                            <td className="px-4 py-2 text-slate-600">{campaign.owner_name ?? '—'}</td>
                            <td className="px-4 py-2">
                                {campaign.reviewed_at ? (
                                    <StatusBadge status="pass" label="reviewed" />
                                ) : (
                                    <StatusBadge status="pending" label="not yet" />
                                )}
                            </td>
                            <td className="px-4 py-2 text-right">{campaign.enrolled}</td>
                            <td className="px-4 py-2 text-right">{campaign.sent}</td>
                            <td className="px-4 py-2 text-right">{campaign.replied}</td>
                        </tr>
                    ))}
                    {campaigns.length === 0 && (
                        <tr>
                            <td colSpan={7} className="px-4 py-6 text-center text-slate-500">
                                No campaigns yet. Create one, pick its lists and mailbox, write the emails, then have
                                its owner review it.
                            </td>
                        </tr>
                    )}
                </tbody>
            </table>
        </AppLayout>
    );
}
