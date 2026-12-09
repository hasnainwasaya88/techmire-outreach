import { Form, Link, router } from '@inertiajs/react';
import type { FormEvent } from 'react';

import Field from '../../components/Field';
import Pagination from '../../components/Pagination';
import Select from '../../components/Select';
import AppLayout from '../../layouts/AppLayout';
import { formatDate, suppressionReasons } from '../../labels';
import type { Paginated, Suppression } from '../../types';

interface Props {
    suppressions: Paginated<Suppression>;
    filters: { q: string; kind: string | null; reason: string | null };
}

export default function Index({ suppressions, filters }: Props) {
    function search(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        const data = Object.fromEntries(
            [...new FormData(event.currentTarget).entries()].filter(([, value]) => value !== ''),
        );
        router.get('/suppression', data, { preserveState: true });
    }

    function remove(entry: Suppression) {
        if (
            confirm(
                `Remove ${entry.value} from the suppression list? Campaigns could email it again once a contact is reactivated.`,
            )
        ) {
            router.delete(`/suppression/${entry.id}`, { preserveScroll: true });
        }
    }

    return (
        <AppLayout title="Suppression list">
            <p className="mb-4 max-w-3xl text-sm text-slate-600">
                Nobody on this list is ever emailed by any campaign, and imports skip them. Add a domain (for example{' '}
                <code>school.sch.uk</code>) to block everyone at a school that asked not to be contacted.
            </p>
            <div className="mb-6 grid grid-cols-1 gap-4 lg:grid-cols-2">
                <Form
                    action="/suppression"
                    method="post"
                    resetOnSuccess
                    className="grid grid-cols-1 gap-3 rounded-lg bg-white p-4 ring-1 ring-slate-200 sm:grid-cols-2"
                >
                    {({ errors, processing }) => (
                        <>
                            <Field
                                label="Email or domain"
                                name="value"
                                placeholder="head@school.sch.uk or school.sch.uk"
                                error={errors.value}
                            />
                            <Select label="Reason" name="reason" options={suppressionReasons} />
                            <div className="sm:col-span-2">
                                <Field
                                    label="Note"
                                    name="note"
                                    placeholder="e.g. Asked by phone, 9 Dec"
                                    error={errors.note}
                                />
                            </div>
                            <div>
                                <button
                                    disabled={processing}
                                    className="rounded-md bg-indigo-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50"
                                >
                                    Add to list
                                </button>
                            </div>
                        </>
                    )}
                </Form>
                <Form
                    action="/suppression/imports"
                    method="post"
                    resetOnSuccess
                    className="flex flex-col gap-3 rounded-lg bg-white p-4 ring-1 ring-slate-200"
                >
                    {({ errors, processing }) => (
                        <>
                            <label className="flex flex-col gap-1 text-sm">
                                <span className="font-medium text-slate-700">Import a list (CSV or Excel)</span>
                                <input type="file" name="file" accept=".csv,.txt,.xlsx" className="text-sm" />
                                <span className="text-xs text-slate-500">
                                    One email address or domain per row, in the first column.
                                </span>
                                {errors.file && <span className="text-xs text-red-600">{errors.file}</span>}
                            </label>
                            <Select label="Reason" name="reason" options={suppressionReasons} />
                            <div className="flex items-center gap-3">
                                <button
                                    disabled={processing}
                                    className="rounded-md bg-white px-4 py-2 text-sm font-medium ring-1 ring-slate-300 disabled:opacity-50"
                                >
                                    Import
                                </button>
                                <a href="/suppression/export" className="text-sm text-indigo-600">
                                    Export the whole list (CSV)
                                </a>
                            </div>
                        </>
                    )}
                </Form>
            </div>

            <form onSubmit={search} className="mb-3 flex flex-wrap items-end gap-3">
                <Field label="Search" name="q" defaultValue={filters.q} />
                <Select
                    label="Type"
                    name="kind"
                    options={[
                        { value: 'email', label: 'Address' },
                        { value: 'domain', label: 'Whole domain' },
                    ]}
                    defaultValue={filters.kind}
                    placeholder="Any"
                />
                <Select
                    label="Reason"
                    name="reason"
                    options={[...suppressionReasons, { value: 'data_deletion', label: 'Data deleted on request' }]}
                    defaultValue={filters.reason}
                    placeholder="Any"
                />
                <button className="rounded-md bg-slate-800 px-4 py-2 text-sm font-medium text-white">Filter</button>
                <Link href="/suppression" className="py-2 text-sm text-slate-600">
                    Clear
                </Link>
            </form>

            <table className="w-full overflow-hidden rounded-lg bg-white text-left text-sm ring-1 ring-slate-200">
                <thead className="bg-slate-50 text-xs text-slate-500 uppercase">
                    <tr>
                        <th className="px-4 py-2">Address / domain</th>
                        <th className="px-4 py-2">Type</th>
                        <th className="px-4 py-2">Reason</th>
                        <th className="px-4 py-2">Note</th>
                        <th className="px-4 py-2">Added</th>
                        <th className="px-4 py-2" />
                    </tr>
                </thead>
                <tbody>
                    {suppressions.data.map((entry) => (
                        <tr key={entry.id} className="border-t border-slate-100">
                            <td className="px-4 py-2 font-mono text-xs">{entry.value}</td>
                            <td className="px-4 py-2">{entry.kind === 'domain' ? 'Whole domain' : 'Address'}</td>
                            <td className="px-4 py-2">{entry.reason.replaceAll('_', ' ')}</td>
                            <td className="px-4 py-2 text-slate-600">{entry.note}</td>
                            <td className="px-4 py-2 text-slate-500">{formatDate(entry.created_at)}</td>
                            <td className="px-4 py-2 text-right">
                                {entry.reason !== 'data_deletion' && (
                                    <button onClick={() => remove(entry)} className="text-red-600">
                                        Remove
                                    </button>
                                )}
                            </td>
                        </tr>
                    ))}
                    {suppressions.data.length === 0 && (
                        <tr>
                            <td colSpan={6} className="px-4 py-6 text-center text-slate-500">
                                Nothing suppressed yet.
                            </td>
                        </tr>
                    )}
                </tbody>
            </table>
            <Pagination page={suppressions} />
        </AppLayout>
    );
}
