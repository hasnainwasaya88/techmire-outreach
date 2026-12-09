import { Form, Link } from '@inertiajs/react';

import Field from '../../components/Field';
import AppLayout from '../../layouts/AppLayout';
import type { Contact } from '../../types';

export default function Index({ contacts, canCreate }: { contacts: Contact[]; canCreate: boolean }) {
    return (
        <AppLayout title="Contacts">
            {canCreate && (
                <Form
                    action="/contacts"
                    method="post"
                    resetOnSuccess
                    className="mb-6 grid grid-cols-1 gap-3 rounded-lg bg-white p-4 ring-1 ring-slate-200 sm:grid-cols-5"
                >
                    {({ errors, processing }) => (
                        <>
                            <Field label="Email" name="email" type="email" error={errors.email} />
                            <Field label="First name" name="first_name" error={errors.first_name} />
                            <Field label="Last name" name="last_name" error={errors.last_name} />
                            <Field label="School / company" name="company" error={errors.company} />
                            <div className="flex items-end">
                                <button
                                    disabled={processing}
                                    className="w-full rounded-md bg-indigo-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50"
                                >
                                    Add contact
                                </button>
                            </div>
                        </>
                    )}
                </Form>
            )}
            <table className="w-full overflow-hidden rounded-lg bg-white text-left text-sm ring-1 ring-slate-200">
                <thead className="bg-slate-50 text-xs text-slate-500 uppercase">
                    <tr>
                        <th className="px-4 py-2">Email</th>
                        <th className="px-4 py-2">Name</th>
                        <th className="px-4 py-2">School / company</th>
                        <th className="px-4 py-2">Status</th>
                    </tr>
                </thead>
                <tbody>
                    {contacts.map((contact) => (
                        <tr key={contact.id} className="border-t border-slate-100">
                            <td className="px-4 py-2">
                                <Link href={`/contacts/${contact.id}`} className="text-indigo-600">
                                    {contact.email}
                                </Link>
                            </td>
                            <td className="px-4 py-2">
                                {[contact.first_name, contact.last_name].filter(Boolean).join(' ')}
                            </td>
                            <td className="px-4 py-2">{contact.company}</td>
                            <td className="px-4 py-2">{contact.status}</td>
                        </tr>
                    ))}
                    {contacts.length === 0 && (
                        <tr>
                            <td colSpan={4} className="px-4 py-6 text-center text-slate-500">
                                No contacts yet.
                            </td>
                        </tr>
                    )}
                </tbody>
            </table>
        </AppLayout>
    );
}
