import { Form, Link, router } from '@inertiajs/react';

import Field from '../../components/Field';
import AppLayout from '../../layouts/AppLayout';
import type { ContactList } from '../../types';

type Row = ContactList & { contacts_count: number };

export default function Index({ lists, canCreate }: { lists: Row[]; canCreate: boolean }) {
    function remove(list: Row) {
        if (confirm(`Delete the list "${list.name}"? Its ${list.contacts_count} contacts are kept.`)) {
            router.delete(`/lists/${list.id}`);
        }
    }

    return (
        <AppLayout title="Lists">
            {canCreate && (
                <Form
                    action="/lists"
                    method="post"
                    resetOnSuccess
                    className="mb-6 grid grid-cols-1 gap-3 rounded-lg bg-white p-4 ring-1 ring-slate-200 sm:grid-cols-3"
                >
                    {({ errors, processing }) => (
                        <>
                            <Field label="List name" name="name" error={errors.name} />
                            <Field label="Description" name="description" error={errors.description} />
                            <div className="flex items-end">
                                <button
                                    disabled={processing}
                                    className="w-full rounded-md bg-indigo-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50"
                                >
                                    Create list
                                </button>
                            </div>
                        </>
                    )}
                </Form>
            )}
            <p className="mb-3 text-sm text-slate-600">
                Tip: filter the{' '}
                <Link href="/contacts" className="text-indigo-600">
                    contacts
                </Link>{' '}
                page and use “Save as list” to turn a segment into a list.
            </p>
            <table className="w-full overflow-hidden rounded-lg bg-white text-left text-sm ring-1 ring-slate-200">
                <thead className="bg-slate-50 text-xs text-slate-500 uppercase">
                    <tr>
                        <th className="px-4 py-2">List</th>
                        <th className="px-4 py-2">Description</th>
                        <th className="px-4 py-2">Contacts</th>
                        <th className="px-4 py-2" />
                    </tr>
                </thead>
                <tbody>
                    {lists.map((list) => (
                        <tr key={list.id} className="border-t border-slate-100">
                            <td className="px-4 py-2">
                                <Link href={`/contacts?list=${list.id}`} className="text-indigo-600">
                                    {list.name}
                                </Link>
                            </td>
                            <td className="px-4 py-2 text-slate-600">{list.description}</td>
                            <td className="px-4 py-2">{list.contacts_count}</td>
                            <td className="px-4 py-2 text-right">
                                {canCreate && (
                                    <button onClick={() => remove(list)} className="text-red-600">
                                        Delete
                                    </button>
                                )}
                            </td>
                        </tr>
                    ))}
                    {lists.length === 0 && (
                        <tr>
                            <td colSpan={4} className="px-4 py-6 text-center text-slate-500">
                                No lists yet.
                            </td>
                        </tr>
                    )}
                </tbody>
            </table>
        </AppLayout>
    );
}
