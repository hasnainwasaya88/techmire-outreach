import { Link, router, useForm } from '@inertiajs/react';
import { useState, type FormEvent } from 'react';

import StatusBadge from '../../components/StatusBadge';
import AppLayout from '../../layouts/AppLayout';
import type { ContactList, Import, ImportPreview } from '../../types';

interface Props {
    import: Import;
    headers: string[];
    mapping: string[];
    sample: string[][];
    preview: ImportPreview | null;
    fields: { key: string; label: string }[];
    list: ContactList | null;
}

const outcomeLabels = {
    create: 'new',
    update: 'update',
    skip: 'exists, skip',
    suppressed: 'suppressed',
    error: 'error',
};

export default function Show({ import: item, headers, mapping, sample, preview, fields, list }: Props) {
    const form = useForm({ mapping });
    const [listName, setListName] = useState('');

    function saveList(event: FormEvent) {
        event.preventDefault();
        router.post('/lists', { name: listName, filters: { import: item.id } }, { preserveScroll: true });
    }
    const errors = form.errors as Record<string, string>;

    function submit(event: FormEvent) {
        event.preventDefault();
        form.put(`/imports/${item.id}`);
    }

    function confirmImport() {
        router.post(`/imports/${item.id}/confirmation`);
    }

    return (
        <AppLayout title={`Import: ${item.file_name}`}>
            <div className="mb-4 flex flex-wrap items-center gap-3 text-sm">
                <h1 className="text-xl font-semibold">{item.file_name}</h1>
                <StatusBadge status={item.status === 'uploaded' ? 'pending' : item.status} label={item.status} />
                <span className="text-slate-600">
                    Source: {item.source} · {item.lawful_basis.replaceAll('_', ' ')} · {item.subscriber_type} · existing
                    contacts: {item.duplicates}
                    {list && <> · list: {list.name}</>}
                    {item.tags && item.tags.length > 0 && <> · tags: {item.tags.join(', ')}</>}
                </span>
                <Link href="/imports" className="ml-auto text-slate-600">
                    All imports
                </Link>
            </div>

            {item.status === 'completed' ? (
                <section className="grid grid-cols-2 gap-4 sm:grid-cols-5">
                    {[
                        ['Added', item.created_count],
                        ['Updated', item.updated_count],
                        ['Skipped (already existed)', item.skipped_count],
                        ['Suppressed (not imported)', item.suppressed_count],
                        ['Rows with errors', item.invalid_rows],
                    ].map(([label, value]) => (
                        <div key={label} className="rounded-lg bg-white p-4 ring-1 ring-slate-200">
                            <p className="text-sm text-slate-500">{label}</p>
                            <p className="text-2xl font-semibold">{value}</p>
                        </div>
                    ))}
                    <p className="col-span-full text-sm text-slate-600">
                        The uploaded file has been deleted.{' '}
                        <Link
                            href={list ? `/contacts?list=${list.id}` : `/contacts?import=${item.id}`}
                            className="text-indigo-600"
                        >
                            View contacts
                        </Link>
                    </p>
                    {!list && item.created_count + item.updated_count > 0 && (
                        <form onSubmit={saveList} className="col-span-full flex flex-wrap items-center gap-2 text-sm">
                            <span className="text-slate-600">
                                Put the {item.created_count + item.updated_count} added and updated contacts in a new
                                list:
                            </span>
                            <input
                                value={listName}
                                onChange={(event) => setListName(event.target.value)}
                                placeholder="List name"
                                className="rounded-md border border-slate-300 px-3 py-1.5"
                            />
                            <button
                                disabled={!listName.trim()}
                                className="rounded-md bg-indigo-600 px-3 py-1.5 font-medium text-white disabled:opacity-50"
                            >
                                Create list
                            </button>
                        </form>
                    )}
                </section>
            ) : (
                <>
                    <form onSubmit={submit} className="mb-6 rounded-lg bg-white p-4 ring-1 ring-slate-200">
                        <h2 className="mb-1 font-semibold">1. Match the columns</h2>
                        <p className="mb-3 text-sm text-slate-600">
                            {item.total_rows} rows. Columns marked “Custom field” are kept under their header name.
                        </p>
                        <div className="overflow-x-auto">
                            <table className="text-left text-sm">
                                <thead>
                                    <tr>
                                        {headers.map((header, index) => (
                                            <th key={index} className="px-2 py-1 align-top">
                                                <p className="mb-1 font-medium">{header}</p>
                                                <select
                                                    value={form.data.mapping[index] ?? ''}
                                                    onChange={(event) =>
                                                        form.setData(
                                                            'mapping',
                                                            form.data.mapping.map((field, i) =>
                                                                i === index ? event.target.value : field,
                                                            ),
                                                        )
                                                    }
                                                    className="rounded-md border border-slate-300 px-2 py-1 text-xs"
                                                >
                                                    {fields.map((field) => (
                                                        <option key={field.key} value={field.key}>
                                                            {field.label}
                                                        </option>
                                                    ))}
                                                </select>
                                            </th>
                                        ))}
                                    </tr>
                                </thead>
                                <tbody>
                                    {sample.map((row, rowIndex) => (
                                        <tr key={rowIndex} className="border-t border-slate-100 text-slate-600">
                                            {headers.map((_, index) => (
                                                <td key={index} className="max-w-48 truncate px-2 py-1">
                                                    {row[index]}
                                                </td>
                                            ))}
                                        </tr>
                                    ))}
                                </tbody>
                            </table>
                        </div>
                        {errors.mapping && <p className="mt-2 text-sm text-red-600">{errors.mapping}</p>}
                        <button
                            disabled={form.processing}
                            className="mt-3 rounded-md bg-indigo-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50"
                        >
                            {preview ? 'Update preview' : 'Check rows'}
                        </button>
                    </form>

                    {preview && (
                        <section className="rounded-lg bg-white p-4 ring-1 ring-slate-200">
                            <h2 className="mb-2 font-semibold">2. Check and confirm</h2>
                            <p className="mb-3 text-sm text-slate-700">
                                {preview.totals.create} new · {preview.totals.update} will be updated ·{' '}
                                {preview.totals.skip} already exist (skipped) · {preview.totals.suppressed} on the
                                suppression list (not imported) ·{' '}
                                <span className={preview.totals.invalid ? 'font-medium text-red-600' : ''}>
                                    {preview.totals.invalid} with errors (not imported)
                                </span>
                            </p>
                            <table className="mb-4 w-full text-left text-sm">
                                <thead className="text-xs text-slate-500 uppercase">
                                    <tr>
                                        <th className="px-2 py-1">Line</th>
                                        <th className="px-2 py-1">Email</th>
                                        <th className="px-2 py-1">Name</th>
                                        <th className="px-2 py-1">Organisation</th>
                                        <th className="px-2 py-1">Result</th>
                                    </tr>
                                </thead>
                                <tbody>
                                    {preview.rows.map((row) => (
                                        <tr key={row.line} className="border-t border-slate-100 align-top">
                                            <td className="px-2 py-1 text-slate-500">{row.line}</td>
                                            <td className="px-2 py-1">{row.email}</td>
                                            <td className="px-2 py-1">{row.name}</td>
                                            <td className="px-2 py-1">{row.company}</td>
                                            <td className="px-2 py-1">
                                                <StatusBadge status={row.outcome} label={outcomeLabels[row.outcome]} />
                                                {row.errors.map((error) => (
                                                    <p key={error} className="text-xs text-red-600">
                                                        {error}
                                                    </p>
                                                ))}
                                            </td>
                                        </tr>
                                    ))}
                                </tbody>
                            </table>
                            <button
                                onClick={confirmImport}
                                disabled={preview.totals.create + preview.totals.update + preview.totals.skip === 0}
                                className="rounded-md bg-green-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50"
                            >
                                Import {preview.totals.create + preview.totals.update} contacts
                            </button>
                        </section>
                    )}
                </>
            )}
        </AppLayout>
    );
}
