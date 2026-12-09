import { Link, router, useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import StatusBadge from '../../components/StatusBadge';
import AppLayout from '../../layouts/AppLayout';
import { contactStatuses, formatDate, lawfulBases, subscriberTypes } from '../../labels';
import type { Contact, ContactActivity, ContactList, Suppression, Tag } from '../../types';

interface Props {
    contact: Contact;
    tags: Tag[];
    lists: ContactList[];
    allLists: ContactList[];
    activities: ContactActivity[];
    suppression: Suppression | null;
    sendable: boolean;
    can: { update: boolean; exportData: boolean; delete: boolean };
}

const textFields = [
    ['first_name', 'First name'],
    ['last_name', 'Last name'],
    ['company', 'School / organisation'],
    ['job_title', 'Job title'],
    ['phone', 'Phone'],
    ['website', 'Website'],
    ['industry', 'Industry / sector'],
    ['city', 'Town / city'],
    ['country', 'Country'],
    ['source', 'Source'],
] as const;

export default function Show({ contact, tags, lists, allLists, activities, suppression, sendable, can }: Props) {
    const form = useForm({
        text: Object.fromEntries(textFields.map(([name]) => [name, contact[name] ?? ''])) as Record<string, string>,
        lawful_basis: contact.lawful_basis,
        subscriber_type: contact.subscriber_type,
        status: contact.status,
        tags: tags.map((tag) => tag.name).join(', '),
        list_ids: lists.map((list) => list.id),
        custom: Object.entries(contact.custom_fields ?? {}) as [string, string][],
    });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.transform(({ custom, text, ...data }) => ({
            ...data,
            ...text,
            custom_fields: Object.fromEntries(custom.filter(([key]) => key.trim() !== '')),
        }));
        form.put(`/contacts/${contact.id}`, { preserveScroll: true });
    }

    function erase() {
        if (
            confirm(
                `Erase ${contact.email}? All of their data and history is deleted. Only a suppression entry is kept so they are never emailed again. This can't be undone.`,
            )
        ) {
            router.delete(`/contacts/${contact.id}`);
        }
    }

    const errors = form.errors as Record<string, string>;
    const input = 'rounded-md border border-slate-300 px-3 py-2 focus:border-indigo-500 focus:outline-none';

    return (
        <AppLayout title={contact.email}>
            <div className="mb-4 flex flex-wrap items-center gap-2">
                <h1 className="mr-2 text-xl font-semibold">{contact.email}</h1>
                <StatusBadge status={contact.status} />
                <StatusBadge
                    status={contact.verification_status === 'unverified' ? 'pending' : contact.verification_status}
                    label={`email ${contact.verification_status}`}
                />
                <StatusBadge
                    status={sendable ? 'pass' : 'fail'}
                    label={sendable ? 'can be emailed' : 'excluded from campaigns'}
                />
            </div>

            {suppression && (
                <p className="mb-4 rounded-md bg-red-50 px-3 py-2 text-sm text-red-700">
                    On the suppression list (
                    {suppression.kind === 'domain' ? `whole domain ${suppression.value}` : 'this address'},{' '}
                    {suppression.reason.replaceAll('_', ' ')}). Campaigns will never email it.
                </p>
            )}
            {contact.verification_reason && (
                <p className="mb-4 text-sm text-slate-600">Email check: {contact.verification_reason}</p>
            )}

            <div className="mb-6 flex flex-wrap gap-2">
                {can.update && (
                    <button
                        onClick={() =>
                            router.post(`/contacts/${contact.id}/verification`, {}, { preserveScroll: true })
                        }
                        className="rounded-md bg-white px-4 py-2 text-sm font-medium ring-1 ring-slate-300"
                    >
                        Check email
                    </button>
                )}
                {can.exportData && (
                    <a
                        href={`/contacts/${contact.id}/data-export`}
                        className="rounded-md bg-white px-4 py-2 text-sm font-medium ring-1 ring-slate-300"
                    >
                        Download their data (subject access)
                    </a>
                )}
                {can.delete && (
                    <button onClick={erase} className="px-4 py-2 text-sm text-red-600">
                        Erase (right to be forgotten)
                    </button>
                )}
                <Link href="/contacts" className="ml-auto px-2 py-2 text-sm text-slate-600">
                    Back to contacts
                </Link>
            </div>

            <div className="grid grid-cols-1 gap-6 lg:grid-cols-3">
                <form
                    onSubmit={submit}
                    className="grid grid-cols-1 gap-4 rounded-lg bg-white p-6 ring-1 ring-slate-200 sm:grid-cols-2 lg:col-span-2"
                >
                    {textFields.map(([name, label]) => (
                        <label key={name} className="flex flex-col gap-1 text-sm">
                            <span className="font-medium text-slate-700">{label}</span>
                            <input
                                value={form.data.text[name]}
                                onChange={(event) =>
                                    form.setData('text', { ...form.data.text, [name]: event.target.value })
                                }
                                readOnly={!can.update}
                                className={input}
                            />
                            {errors[name] && <span className="text-xs text-red-600">{errors[name]}</span>}
                        </label>
                    ))}
                    <label className="flex flex-col gap-1 text-sm">
                        <span className="font-medium text-slate-700">Lawful basis</span>
                        <select
                            value={form.data.lawful_basis}
                            onChange={(event) =>
                                form.setData('lawful_basis', event.target.value as Contact['lawful_basis'])
                            }
                            className={input}
                        >
                            {lawfulBases.map((option) => (
                                <option key={option.value} value={option.value}>
                                    {option.label}
                                </option>
                            ))}
                        </select>
                    </label>
                    <label className="flex flex-col gap-1 text-sm">
                        <span className="font-medium text-slate-700">Subscriber type</span>
                        <select
                            value={form.data.subscriber_type}
                            onChange={(event) =>
                                form.setData('subscriber_type', event.target.value as Contact['subscriber_type'])
                            }
                            className={input}
                        >
                            {subscriberTypes.map((option) => (
                                <option key={option.value} value={option.value}>
                                    {option.label}
                                </option>
                            ))}
                        </select>
                    </label>
                    <label className="flex flex-col gap-1 text-sm">
                        <span className="font-medium text-slate-700">Status</span>
                        <select
                            value={form.data.status}
                            onChange={(event) => form.setData('status', event.target.value as Contact['status'])}
                            className={input}
                        >
                            {contactStatuses.map((option) => (
                                <option key={option.value} value={option.value}>
                                    {option.label}
                                </option>
                            ))}
                        </select>
                        <span className="text-xs text-slate-500">
                            Anything but Active also adds the address to the suppression list.
                        </span>
                        {errors.status && <span className="text-xs text-red-600">{errors.status}</span>}
                    </label>
                    <label className="flex flex-col gap-1 text-sm">
                        <span className="font-medium text-slate-700">Tags</span>
                        <input
                            value={form.data.tags}
                            onChange={(event) => form.setData('tags', event.target.value)}
                            placeholder="secondary, london, head teacher"
                            className={input}
                        />
                        <span className="text-xs text-slate-500">Separate with commas.</span>
                    </label>

                    <fieldset className="text-sm sm:col-span-2">
                        <legend className="mb-1 font-medium text-slate-700">Lists</legend>
                        <div className="flex flex-wrap gap-3">
                            {allLists.map((list) => (
                                <label key={list.id} className="flex items-center gap-1">
                                    <input
                                        type="checkbox"
                                        checked={form.data.list_ids.includes(list.id)}
                                        onChange={(event) =>
                                            form.setData(
                                                'list_ids',
                                                event.target.checked
                                                    ? [...form.data.list_ids, list.id]
                                                    : form.data.list_ids.filter((id) => id !== list.id),
                                            )
                                        }
                                    />
                                    {list.name}
                                </label>
                            ))}
                            {allLists.length === 0 && <span className="text-slate-500">No lists yet.</span>}
                        </div>
                    </fieldset>

                    <fieldset className="text-sm sm:col-span-2">
                        <legend className="mb-1 font-medium text-slate-700">Custom fields</legend>
                        <div className="flex flex-col gap-2">
                            {form.data.custom.map(([key, value], index) => (
                                <div key={index} className="flex gap-2">
                                    <input
                                        value={key}
                                        placeholder="Field"
                                        onChange={(event) =>
                                            form.setData(
                                                'custom',
                                                form.data.custom.map((pair, i) =>
                                                    i === index ? [event.target.value, pair[1]] : pair,
                                                ),
                                            )
                                        }
                                        className={`${input} w-1/3`}
                                    />
                                    <input
                                        value={value}
                                        placeholder="Value"
                                        onChange={(event) =>
                                            form.setData(
                                                'custom',
                                                form.data.custom.map((pair, i) =>
                                                    i === index ? [pair[0], event.target.value] : pair,
                                                ),
                                            )
                                        }
                                        className={`${input} flex-1`}
                                    />
                                </div>
                            ))}
                            <button
                                type="button"
                                onClick={() => form.setData('custom', [...form.data.custom, ['', '']])}
                                className="self-start text-indigo-600"
                            >
                                + Add field
                            </button>
                        </div>
                    </fieldset>

                    {can.update && (
                        <div className="sm:col-span-2">
                            <button
                                disabled={form.processing}
                                className="rounded-md bg-indigo-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50"
                            >
                                Save
                            </button>
                        </div>
                    )}
                </form>

                <section className="rounded-lg bg-white p-4 ring-1 ring-slate-200">
                    <h2 className="mb-3 font-semibold">Activity</h2>
                    <ul className="space-y-3 text-sm">
                        {activities.map((activity) => (
                            <li key={activity.id} className="flex items-start gap-3">
                                <StatusBadge
                                    status={
                                        activity.kind === 'suppressed' || activity.kind === 'opted_out'
                                            ? 'fail'
                                            : 'pending'
                                    }
                                    label={activity.kind.replaceAll('_', ' ')}
                                />
                                <div className="min-w-0 flex-1">
                                    <p className="break-words">{activity.description}</p>
                                    <p className="text-xs text-slate-400">{formatDate(activity.created_at)}</p>
                                </div>
                            </li>
                        ))}
                        {activities.length === 0 && <li className="text-slate-500">Nothing yet.</li>}
                    </ul>
                    <p className="mt-4 text-xs text-slate-500">
                        Added {formatDate(contact.created_at)}
                        {contact.import_id && (
                            <>
                                {' '}
                                by{' '}
                                <Link href={`/imports/${contact.import_id}`} className="text-indigo-600">
                                    import #{contact.import_id}
                                </Link>
                            </>
                        )}
                        . Last activity {formatDate(contact.last_activity_at)}.
                    </p>
                </section>
            </div>
        </AppLayout>
    );
}
