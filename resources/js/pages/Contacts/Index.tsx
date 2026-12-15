import { Form, Link, router } from '@inertiajs/react';
import { useState, type FormEvent } from 'react';

import Field from '../../components/Field';
import Pagination from '../../components/Pagination';
import Select from '../../components/Select';
import StatusBadge from '../../components/StatusBadge';
import AppLayout from '../../layouts/AppLayout';
import { contactStatuses, lawfulBases, subscriberTypes, verificationStatuses } from '../../labels';
import type { Contact, ContactFilters, ContactList, Paginated, Tag } from '../../types';

interface Props {
    contacts: Paginated<Contact>;
    filters: ContactFilters;
    tags: Tag[];
    lists: ContactList[];
    countries: string[];
    industries: string[];
    can: { create: boolean; export: boolean; createList: boolean };
}

function queryString(filters: Partial<ContactFilters>): string {
    const params = new URLSearchParams();
    Object.entries(filters).forEach(([key, value]) => {
        if (key !== 'page' && value !== null && value !== undefined && value !== '') {
            params.set(key, String(value));
        }
    });
    return params.toString();
}

export default function Index({ contacts, filters, tags, lists, countries, industries, can }: Props) {
    const [adding, setAdding] = useState(false);
    const [importingResults, setImportingResults] = useState(false);
    const [listName, setListName] = useState('');
    const [selected, setSelected] = useState<number[]>([]);
    const [targetList, setTargetList] = useState('');
    const pageIds = contacts.data.map((contact) => contact.id);
    const allOnPage = pageIds.length > 0 && pageIds.every((id) => selected.includes(id));
    const query = queryString(filters);
    const filtered = query !== '';

    function applyFilters(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        const data = Object.fromEntries(
            [...new FormData(event.currentTarget).entries()].filter(([, value]) => value !== ''),
        );
        router.get('/contacts', data, { preserveState: true });
    }

    function verify() {
        router.post(`/contacts/verification-runs${query ? `?${query}` : ''}`, {}, { preserveScroll: true });
    }

    function saveList(event: FormEvent) {
        event.preventDefault();
        router.post(
            '/lists',
            { name: listName, filters: { ...filters } as Record<string, string | number | null> },
            { preserveScroll: true, onSuccess: () => setListName('') },
        );
    }

    function toggle(id: number) {
        setSelected((current) => (current.includes(id) ? current.filter((other) => other !== id) : [...current, id]));
    }

    function togglePage() {
        setSelected((current) =>
            allOnPage ? current.filter((id) => !pageIds.includes(id)) : [...new Set([...current, ...pageIds])],
        );
    }

    function addSelected(event: FormEvent) {
        event.preventDefault();
        const done = { preserveScroll: true, onSuccess: () => setSelected([]) };
        if (targetList === 'new') {
            router.post('/lists', { name: listName, contact_ids: selected }, done);
        } else {
            router.post(`/lists/${targetList}/contacts`, { contact_ids: selected }, done);
        }
    }

    return (
        <AppLayout title="Contacts">
            <div className="mb-4 flex flex-wrap items-center gap-2">
                {can.create && (
                    <>
                        <Link
                            href="/imports/create"
                            className="rounded-md bg-indigo-600 px-4 py-2 text-sm font-medium text-white"
                        >
                            Import CSV / Excel
                        </Link>
                        <button
                            onClick={() => setAdding(!adding)}
                            className="rounded-md bg-white px-4 py-2 text-sm font-medium ring-1 ring-slate-300"
                        >
                            Add one contact
                        </button>
                        <button
                            onClick={verify}
                            className="rounded-md bg-white px-4 py-2 text-sm font-medium ring-1 ring-slate-300"
                            title="Checks syntax, that the domain exists and that it accepts mail (MX), for up to 500 unverified contacts matching the filters."
                        >
                            Verify unverified
                        </button>
                        <button
                            onClick={() => setImportingResults(!importingResults)}
                            className="rounded-md bg-white px-4 py-2 text-sm font-medium ring-1 ring-slate-300"
                            title="Upload the results file from Email Awesome, ZeroBounce, NeverBounce or MillionVerifier."
                        >
                            Import verification results
                        </button>
                    </>
                )}
                {can.export && (
                    <a
                        href={`/contacts/export${query ? `?${query}` : ''}`}
                        className="rounded-md bg-white px-4 py-2 text-sm font-medium ring-1 ring-slate-300"
                    >
                        Export CSV
                    </a>
                )}
            </div>

            {importingResults && can.create && (
                <Form
                    action="/contacts/verification-imports"
                    method="post"
                    resetOnSuccess
                    onSuccess={() => setImportingResults(false)}
                    className="mb-6 grid grid-cols-1 gap-3 rounded-lg bg-white p-4 ring-1 ring-slate-200 sm:grid-cols-4"
                >
                    {({ errors, processing }) => (
                        <>
                            <p className="text-sm text-slate-600 sm:col-span-4">
                                Upload the full results file from your email checker (CSV or Excel). Each address in the
                                file updates the matching contact's email check: valid, invalid, or risky (catch-all,
                                unknown). Addresses that aren't in your contacts are ignored; nothing is created.
                                Campaigns only email addresses that are valid.
                            </p>
                            <label className="flex flex-col gap-1 text-sm sm:col-span-2">
                                <span className="font-medium">Results file</span>
                                <input type="file" name="file" accept=".csv,.txt,.xlsx" />
                                {errors.file && <span className="text-xs text-red-600">{errors.file}</span>}
                            </label>
                            <Field label="Checker" name="source" defaultValue="Email Awesome" error={errors.source} />
                            <div />
                            <Field
                                label="Email column (if not found)"
                                name="email_column"
                                placeholder="e.g. Email"
                                error={errors.email_column}
                            />
                            <Field
                                label="Result column (if not found)"
                                name="result_column"
                                placeholder="e.g. Validation Result"
                                error={errors.result_column}
                            />
                            <div className="flex items-end sm:col-span-2">
                                <button
                                    disabled={processing}
                                    className="rounded-md bg-indigo-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50"
                                >
                                    {processing ? 'Importing…' : 'Import results'}
                                </button>
                            </div>
                        </>
                    )}
                </Form>
            )}

            {adding && can.create && (
                <Form
                    action="/contacts"
                    method="post"
                    resetOnSuccess
                    onSuccess={() => setAdding(false)}
                    className="mb-6 grid grid-cols-1 gap-3 rounded-lg bg-white p-4 ring-1 ring-slate-200 sm:grid-cols-4"
                >
                    {({ errors, processing }) => (
                        <>
                            <Field label="Email" name="email" type="email" error={errors.email} />
                            <Field label="First name" name="first_name" error={errors.first_name} />
                            <Field label="Last name" name="last_name" error={errors.last_name} />
                            <Field label="School / organisation" name="company" error={errors.company} />
                            <Field label="Job title" name="job_title" error={errors.job_title} />
                            <Field label="Source" name="source" placeholder="e.g. Met at BETT" error={errors.source} />
                            <Select label="Lawful basis" name="lawful_basis" options={lawfulBases} />
                            <Select label="Subscriber type" name="subscriber_type" options={subscriberTypes} />
                            <div className="flex items-end sm:col-span-4">
                                <button
                                    disabled={processing}
                                    className="rounded-md bg-indigo-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50"
                                >
                                    Add contact
                                </button>
                            </div>
                        </>
                    )}
                </Form>
            )}

            <form
                onSubmit={applyFilters}
                className="mb-4 grid grid-cols-2 gap-3 rounded-lg bg-white p-4 ring-1 ring-slate-200 lg:grid-cols-8"
            >
                <div className="col-span-2">
                    <Field label="Search" name="q" defaultValue={filters.q} placeholder="Email, name or school" />
                </div>
                <Select
                    label="Status"
                    name="status"
                    options={contactStatuses}
                    defaultValue={filters.status}
                    placeholder="Any"
                />
                <Select
                    label="Verification"
                    name="verification"
                    options={verificationStatuses}
                    defaultValue={filters.verification}
                    placeholder="Any"
                />
                <Select
                    label="Tag"
                    name="tag"
                    options={tags.map((tag) => ({ value: String(tag.id), label: tag.name }))}
                    defaultValue={filters.tag}
                    placeholder="Any"
                />
                <Select
                    label="List"
                    name="list"
                    options={lists.map((list) => ({ value: String(list.id), label: list.name }))}
                    defaultValue={filters.list}
                    placeholder="Any"
                />
                <Select
                    label="Country"
                    name="country"
                    options={countries.map((country) => ({ value: country, label: country }))}
                    defaultValue={filters.country}
                    placeholder="Any"
                />
                <Select
                    label="Industry"
                    name="industry"
                    options={industries.map((industry) => ({ value: industry, label: industry }))}
                    defaultValue={filters.industry}
                    placeholder="Any"
                />
                <div className="col-span-2 flex items-end gap-2 lg:col-span-8">
                    <button className="rounded-md bg-slate-800 px-4 py-2 text-sm font-medium text-white">Filter</button>
                    {filtered && (
                        <Link href="/contacts" className="px-2 text-sm text-slate-600">
                            Clear
                        </Link>
                    )}
                    <span className="ml-auto text-sm text-slate-500">{contacts.total} contacts</span>
                </div>
            </form>

            {can.createList && selected.length > 0 && (
                <form
                    onSubmit={addSelected}
                    className="mb-4 flex flex-wrap items-center gap-2 rounded-lg bg-indigo-50 p-3 text-sm ring-1 ring-indigo-200"
                >
                    <span className="font-medium text-indigo-900">{selected.length} selected — add them to</span>
                    <select
                        value={targetList}
                        onChange={(event) => setTargetList(event.target.value)}
                        className="rounded-md border border-slate-300 px-3 py-1.5"
                    >
                        <option value="">Choose a list…</option>
                        {lists.map((list) => (
                            <option key={list.id} value={String(list.id)}>
                                {list.name}
                            </option>
                        ))}
                        <option value="new">A new list…</option>
                    </select>
                    {targetList === 'new' && (
                        <input
                            value={listName}
                            onChange={(event) => setListName(event.target.value)}
                            placeholder="New list name"
                            className="rounded-md border border-slate-300 px-3 py-1.5"
                        />
                    )}
                    <button
                        disabled={!targetList || (targetList === 'new' && !listName.trim())}
                        className="rounded-md bg-indigo-600 px-3 py-1.5 font-medium text-white disabled:opacity-50"
                    >
                        Add to list
                    </button>
                    <button type="button" onClick={() => setSelected([])} className="px-2 text-slate-600">
                        Clear selection
                    </button>
                </form>
            )}

            {can.createList && contacts.total > 0 && selected.length === 0 && (
                <form onSubmit={saveList} className="mb-4 flex flex-wrap items-center gap-2 text-sm">
                    <span className="text-slate-600">
                        Save {filtered ? `these ${contacts.total} filtered` : `all ${contacts.total}`} contacts as a
                        list (every page, not just this one):
                    </span>
                    <input
                        value={listName}
                        onChange={(event) => setListName(event.target.value)}
                        placeholder="List name"
                        className="rounded-md border border-slate-300 px-3 py-1.5"
                    />
                    <button
                        disabled={!listName.trim()}
                        className="rounded-md bg-white px-3 py-1.5 font-medium ring-1 ring-slate-300 disabled:opacity-50"
                    >
                        Save list
                    </button>
                </form>
            )}

            <table className="w-full overflow-hidden rounded-lg bg-white text-left text-sm ring-1 ring-slate-200">
                <thead className="bg-slate-50 text-xs text-slate-500 uppercase">
                    <tr>
                        {can.createList && (
                            <th className="w-8 px-4 py-2">
                                <input
                                    type="checkbox"
                                    aria-label="Select all on this page"
                                    checked={allOnPage}
                                    onChange={togglePage}
                                />
                            </th>
                        )}
                        <th className="px-4 py-2">Email</th>
                        <th className="px-4 py-2">Name</th>
                        <th className="px-4 py-2">School / organisation</th>
                        <th className="px-4 py-2">Country</th>
                        <th className="px-4 py-2">Status</th>
                        <th className="px-4 py-2">Email check</th>
                    </tr>
                </thead>
                <tbody>
                    {contacts.data.map((contact) => (
                        <tr key={contact.id} className="border-t border-slate-100">
                            {can.createList && (
                                <td className="px-4 py-2">
                                    <input
                                        type="checkbox"
                                        aria-label={`Select ${contact.email}`}
                                        checked={selected.includes(contact.id)}
                                        onChange={() => toggle(contact.id)}
                                    />
                                </td>
                            )}
                            <td className="px-4 py-2">
                                <Link href={`/contacts/${contact.id}`} className="text-indigo-600">
                                    {contact.email}
                                </Link>
                            </td>
                            <td className="px-4 py-2">
                                {[contact.first_name, contact.last_name].filter(Boolean).join(' ')}
                            </td>
                            <td className="px-4 py-2">{contact.company}</td>
                            <td className="px-4 py-2">{contact.country}</td>
                            <td className="px-4 py-2">
                                <StatusBadge status={contact.status} />
                            </td>
                            <td className="px-4 py-2">
                                <StatusBadge
                                    status={
                                        contact.verification_status === 'unverified'
                                            ? 'pending'
                                            : contact.verification_status
                                    }
                                    label={contact.verification_status}
                                />
                            </td>
                        </tr>
                    ))}
                    {contacts.data.length === 0 && (
                        <tr>
                            <td colSpan={can.createList ? 7 : 6} className="px-4 py-6 text-center text-slate-500">
                                {filtered
                                    ? 'No contacts match these filters.'
                                    : 'No contacts yet. Import a CSV to get started.'}
                            </td>
                        </tr>
                    )}
                </tbody>
            </table>
            <Pagination page={contacts} />
        </AppLayout>
    );
}
