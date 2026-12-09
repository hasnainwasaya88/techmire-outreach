import { Form } from '@inertiajs/react';

import Field from '../../components/Field';
import Select from '../../components/Select';
import AppLayout from '../../layouts/AppLayout';
import { lawfulBases, subscriberTypes } from '../../labels';
import type { ContactList } from '../../types';

export default function Create({ lists }: { lists: ContactList[] }) {
    return (
        <AppLayout title="Import contacts">
            <Form
                action="/imports"
                method="post"
                className="grid max-w-2xl grid-cols-1 gap-4 rounded-lg bg-white p-6 ring-1 ring-slate-200 sm:grid-cols-2"
            >
                {({ errors, processing }) => (
                    <>
                        <label className="flex flex-col gap-1 text-sm sm:col-span-2">
                            <span className="font-medium text-slate-700">File (CSV or Excel .xlsx, up to 10 MB)</span>
                            <input type="file" name="file" accept=".csv,.txt,.xlsx,.xls" className="text-sm" />
                            <span className="text-xs text-slate-500">
                                First row must be the column headers. You'll choose which column is which next.
                            </span>
                            {errors.file && <span className="text-xs text-red-600">{errors.file}</span>}
                        </label>
                        <div className="sm:col-span-2">
                            <Field
                                label="Source"
                                name="source"
                                placeholder="e.g. GIAS export, December 2026"
                                hint="Where this data came from. Kept on every contact for your records."
                                error={errors.source}
                            />
                        </div>
                        <Select
                            label="Lawful basis"
                            name="lawful_basis"
                            options={lawfulBases}
                            placeholder="Choose…"
                            error={errors.lawful_basis}
                        />
                        <Select
                            label="Subscriber type"
                            name="subscriber_type"
                            options={subscriberTypes}
                            placeholder="Choose…"
                            error={errors.subscriber_type}
                        />
                        <Select
                            label="Contacts that already exist"
                            name="duplicates"
                            options={[
                                { value: 'skip', label: 'Keep their details (skip)' },
                                { value: 'update', label: 'Fill in details from the file (update)' },
                            ]}
                            hint="Matched by email across your whole organisation."
                        />
                        <Select
                            label="Add to list"
                            name="contact_list_id"
                            options={lists.map((list) => ({ value: String(list.id), label: list.name }))}
                            placeholder="No list"
                            error={errors.contact_list_id}
                        />
                        <Field label="…or a new list named" name="new_list" error={errors.new_list} />
                        <Field
                            label="Tags for every contact"
                            name="tags"
                            placeholder="secondary, london"
                            error={errors.tags}
                        />
                        <div className="sm:col-span-2">
                            <button
                                disabled={processing}
                                className="rounded-md bg-indigo-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50"
                            >
                                Upload and map columns
                            </button>
                        </div>
                    </>
                )}
            </Form>
        </AppLayout>
    );
}
