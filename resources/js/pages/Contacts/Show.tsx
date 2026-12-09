import { Form, Link } from '@inertiajs/react';

import Field from '../../components/Field';
import AppLayout from '../../layouts/AppLayout';
import type { Contact } from '../../types';

export default function Show({ contact }: { contact: Contact }) {
    return (
        <AppLayout title={contact.email}>
            <Form
                action={`/contacts/${contact.id}`}
                method="put"
                className="grid max-w-xl grid-cols-1 gap-4 rounded-lg bg-white p-6 ring-1 ring-slate-200"
            >
                {({ errors, processing }) => (
                    <>
                        <Field
                            label="First name"
                            name="first_name"
                            defaultValue={contact.first_name}
                            error={errors.first_name}
                        />
                        <Field
                            label="Last name"
                            name="last_name"
                            defaultValue={contact.last_name}
                            error={errors.last_name}
                        />
                        <Field
                            label="School / company"
                            name="company"
                            defaultValue={contact.company}
                            error={errors.company}
                        />
                        <Field
                            label="Job title"
                            name="job_title"
                            defaultValue={contact.job_title}
                            error={errors.job_title}
                        />
                        <div className="flex items-center gap-3">
                            <button
                                disabled={processing}
                                className="rounded-md bg-indigo-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50"
                            >
                                Save
                            </button>
                            <Link
                                href={`/contacts/${contact.id}`}
                                method="delete"
                                as="button"
                                className="text-sm text-red-600"
                            >
                                Delete
                            </Link>
                        </div>
                    </>
                )}
            </Form>
        </AppLayout>
    );
}
