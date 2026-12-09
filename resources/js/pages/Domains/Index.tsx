import { Form, Link } from '@inertiajs/react';

import Field from '../../components/Field';
import StatusBadge from '../../components/StatusBadge';
import AppLayout from '../../layouts/AppLayout';
import type { Domain } from '../../types';

export default function Index({ domains, canManage }: { domains: Domain[]; canManage: boolean }) {
    return (
        <AppLayout title="Domains">
            {canManage && (
                <Form
                    action="/domains"
                    method="post"
                    resetOnSuccess
                    className="mb-6 grid grid-cols-1 gap-3 rounded-lg bg-white p-4 ring-1 ring-slate-200 sm:grid-cols-4"
                >
                    {({ errors, processing }) => (
                        <>
                            <Field label="Domain" name="name" placeholder="techmiresolutions.com" error={errors.name} />
                            <Field
                                label="DKIM selector"
                                name="dkim_selector"
                                placeholder="google"
                                error={errors.dkim_selector}
                            />
                            <Field
                                label="Daily limit (all mailboxes)"
                                name="daily_limit"
                                type="number"
                                min={1}
                                defaultValue={200}
                                error={errors.daily_limit}
                            />
                            <div className="flex items-end">
                                <button
                                    disabled={processing}
                                    className="w-full rounded-md bg-indigo-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50"
                                >
                                    Add domain
                                </button>
                            </div>
                        </>
                    )}
                </Form>
            )}
            <table className="w-full overflow-hidden rounded-lg bg-white text-left text-sm ring-1 ring-slate-200">
                <thead className="bg-slate-50 text-xs text-slate-500 uppercase">
                    <tr>
                        <th className="px-4 py-2">Domain</th>
                        <th className="px-4 py-2">SPF</th>
                        <th className="px-4 py-2">DKIM</th>
                        <th className="px-4 py-2">DMARC</th>
                        <th className="px-4 py-2">MX</th>
                        <th className="px-4 py-2">Daily limit</th>
                        <th className="px-4 py-2">Last checked</th>
                    </tr>
                </thead>
                <tbody>
                    {domains.map((domain) => (
                        <tr key={domain.id} className="border-t border-slate-100">
                            <td className="px-4 py-2">
                                <Link href={`/domains/${domain.id}`} className="text-indigo-600">
                                    {domain.name}
                                </Link>
                            </td>
                            <td className="px-4 py-2">
                                <StatusBadge status={domain.spf_status} />
                            </td>
                            <td className="px-4 py-2">
                                <StatusBadge status={domain.dkim_status} />
                            </td>
                            <td className="px-4 py-2">
                                <StatusBadge status={domain.dmarc_status} />
                            </td>
                            <td className="px-4 py-2">
                                <StatusBadge status={domain.mx_status} />
                            </td>
                            <td className="px-4 py-2">{domain.daily_limit}</td>
                            <td className="px-4 py-2 text-slate-500">
                                {domain.checked_at ? new Date(domain.checked_at).toLocaleString() : 'Never'}
                            </td>
                        </tr>
                    ))}
                    {domains.length === 0 && (
                        <tr>
                            <td colSpan={7} className="px-4 py-6 text-center text-slate-500">
                                No domains yet. Add the domain you send from to check its SPF, DKIM and DMARC.
                            </td>
                        </tr>
                    )}
                </tbody>
            </table>
        </AppLayout>
    );
}
