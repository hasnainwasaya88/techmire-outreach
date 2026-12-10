import { Form, router } from '@inertiajs/react';
import { useState } from 'react';

import Field from '../../components/Field';
import AppLayout from '../../layouts/AppLayout';

interface Props {
    organization: {
        id: number;
        name: string;
        retention_months: number;
        sender_name: string | null;
        postal_address: string | null;
        daily_send_limit: number;
    };
    canUpdate: boolean;
    members: Member[];
}

interface Member {
    id: number;
    name: string;
    email: string;
    role: string | null;
    last_login: string | null;
    password_set: boolean;
}

const ROLES: Record<string, string> = {
    super_admin: 'Super admin',
    org_admin: 'Admin',
    campaign_manager: 'Campaign manager',
    sales_rep: 'Sales rep',
    analyst: 'Analyst',
};

function Team({ members }: { members: Member[] }) {
    const [sending, setSending] = useState<number | null>(null);
    const [notice, setNotice] = useState<{ ok: boolean; text: string } | null>(null);

    function sendAccessEmail(member: Member) {
        if (!confirm(`Email ${member.email} a link to set a new password? Any earlier link stops working.`)) return;
        setSending(member.id);
        router.post(
            `/members/${member.id}/access-email`,
            {},
            {
                preserveScroll: true,
                onSuccess: (page) => {
                    const { status, error } = page.props as { status?: string; error?: string };
                    setNotice(error ? { ok: false, text: error } : { ok: true, text: status ?? 'Sent.' });
                },
                onError: () => setNotice({ ok: false, text: 'Sending failed. Try again.' }),
                onFinish: () => setSending(null),
            },
        );
    }

    return (
        <section className="mt-6 max-w-4xl rounded-lg bg-white p-6 ring-1 ring-slate-200">
            <h2 className="font-semibold">Team</h2>
            <p className="mt-1 text-sm text-slate-500">
                "Send access email" emails the person the app's link and a one-time link to set their password (valid 60
                minutes), from their own mailbox or, if they have none, an admin's.
            </p>
            {notice && (
                <div
                    role="status"
                    className={`mt-3 rounded-md px-3 py-2 text-sm ${notice.ok ? 'bg-green-50 text-green-700' : 'bg-red-50 text-red-700'}`}
                >
                    {notice.text}
                </div>
            )}
            <table className="mt-4 w-full text-left text-sm">
                <thead className="text-xs text-slate-500 uppercase">
                    <tr>
                        <th className="py-2">Name</th>
                        <th>Email</th>
                        <th>Role</th>
                        <th>Last sign-in</th>
                        <th>Own password</th>
                        <th />
                    </tr>
                </thead>
                <tbody className="divide-y divide-slate-100">
                    {members.map((member) => (
                        <tr key={member.id}>
                            <td className="py-2 font-medium">{member.name}</td>
                            <td>{member.email}</td>
                            <td>{member.role ? (ROLES[member.role] ?? member.role) : '-'}</td>
                            <td>{member.last_login ? new Date(member.last_login).toLocaleString('en-GB') : 'Never'}</td>
                            <td>{member.password_set ? 'Yes' : 'Not yet'}</td>
                            <td className="text-right">
                                <button
                                    className="rounded-md bg-white px-3 py-1.5 text-xs font-medium text-indigo-700 ring-1 ring-indigo-300 disabled:opacity-50"
                                    disabled={sending !== null}
                                    onClick={() => sendAccessEmail(member)}
                                >
                                    {sending === member.id ? 'Sending...' : 'Send access email'}
                                </button>
                            </td>
                        </tr>
                    ))}
                </tbody>
            </table>
        </section>
    );
}

export default function Show({ organization, canUpdate, members }: Props) {
    return (
        <AppLayout title="Settings">
            <Form
                action="/settings"
                method="put"
                className="flex max-w-xl flex-col gap-4 rounded-lg bg-white p-6 ring-1 ring-slate-200"
            >
                {({ errors, processing }) => (
                    <>
                        <h2 className="font-semibold">Campaign emails</h2>
                        <Field
                            label="Company name"
                            name="sender_name"
                            defaultValue={organization.sender_name}
                            readOnly={!canUpdate}
                            placeholder="Techmire Solutions"
                            hint="Used as the sender name when a mailbox has none."
                            error={errors.sender_name}
                        />
                        <Field
                            label="Postal address (optional)"
                            name="postal_address"
                            defaultValue={organization.postal_address}
                            readOnly={!canUpdate}
                            hint="If filled in, it's added to the footer of every campaign email after the company name."
                            error={errors.postal_address}
                        />
                        <Field
                            label="Most campaign emails a day, across the whole organisation"
                            name="daily_send_limit"
                            type="number"
                            min={1}
                            max={10000}
                            defaultValue={organization.daily_send_limit}
                            readOnly={!canUpdate}
                            error={errors.daily_send_limit}
                        />
                        <h2 className="font-semibold">Data retention</h2>
                        <Field
                            label="Delete contacts after this many months without activity"
                            name="retention_months"
                            type="number"
                            min={1}
                            max={120}
                            defaultValue={organization.retention_months}
                            readOnly={!canUpdate}
                            hint="Checked every night at 03:00. Suppression entries are always kept, so opted-out people stay blocked."
                            error={errors.retention_months}
                        />
                        {canUpdate && (
                            <button
                                disabled={processing}
                                className="self-start rounded-md bg-indigo-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50"
                            >
                                Save
                            </button>
                        )}
                    </>
                )}
            </Form>
            {canUpdate && members.length > 0 && <Team members={members} />}
        </AppLayout>
    );
}
