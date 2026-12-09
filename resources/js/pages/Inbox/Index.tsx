import { Form, Link, router } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';

import Field from '../../components/Field';
import Pagination from '../../components/Pagination';
import Select from '../../components/Select';
import AppLayout from '../../layouts/AppLayout';
import { formatDate } from '../../labels';
import type { Paginated } from '../../types';

type Category = 'reply' | 'interested' | 'not_interested' | 'auto_reply' | 'unsubscribe' | 'bounce' | 'soft_bounce';

interface InboxContact {
    id: number;
    name: string | null;
    email: string;
    company: string | null;
    job_title: string | null;
    status: string;
}

interface ConversationRow {
    id: number;
    subject: string | null;
    category: Category | null;
    is_unread: boolean;
    last_inbound_at: string | null;
    snippet: string;
    contact: InboxContact | null;
    mailbox: string | null;
}

interface InboxMessage {
    id: number;
    direction: 'inbound' | 'outbound';
    from_email: string | null;
    from_name: string | null;
    to_email: string | null;
    subject: string | null;
    category: Category | null;
    status: string;
    fresh: string;
    has_quote: boolean;
    body: string;
    at: string;
}

interface SelectedConversation {
    id: number;
    subject: string | null;
    category: Category | null;
    contact: InboxContact | null;
    mailbox: { id: number; email: string; from_name: string | null } | null;
    messages: InboxMessage[];
    can_reply: boolean;
}

interface Props {
    conversations: Paginated<ConversationRow>;
    filters: { q: string; mailbox: number | null; category: Category | null; unread: boolean };
    mailboxes: { id: number; email: string }[];
    selected: SelectedConversation | null;
    last_synced_at: string | null;
    sync_errors: { email: string; error: string }[];
    categories: Category[];
}

export const categoryLabels: Record<Category, string> = {
    reply: 'Reply',
    interested: 'Interested',
    not_interested: 'Not interested',
    auto_reply: 'Auto-reply',
    unsubscribe: 'Unsubscribe',
    bounce: 'Bounce',
    soft_bounce: 'Soft bounce',
};

const categoryTones: Record<Category, string> = {
    reply: 'bg-indigo-50 text-indigo-700 ring-indigo-200',
    interested: 'bg-green-50 text-green-700 ring-green-200',
    not_interested: 'bg-slate-100 text-slate-600 ring-slate-200',
    auto_reply: 'bg-slate-100 text-slate-600 ring-slate-200',
    unsubscribe: 'bg-red-50 text-red-700 ring-red-200',
    bounce: 'bg-red-50 text-red-700 ring-red-200',
    soft_bounce: 'bg-amber-50 text-amber-700 ring-amber-200',
};

function CategoryBadge({ category }: { category: Category | null }) {
    if (!category) {
        return null;
    }
    return (
        <span
            className={`inline-flex shrink-0 items-center rounded-full px-2 py-0.5 text-xs font-medium whitespace-nowrap ring-1 ${categoryTones[category]}`}
        >
            {categoryLabels[category]}
        </span>
    );
}

function contactName(contact: InboxContact | null, fallback = 'Unknown sender') {
    return contact?.name || contact?.email || fallback;
}

function query(filters: Props['filters']) {
    const params = new URLSearchParams();
    if (filters.q) params.set('q', filters.q);
    if (filters.mailbox) params.set('mailbox', String(filters.mailbox));
    if (filters.category) params.set('category', filters.category);
    if (filters.unread) params.set('unread', 'true');
    const text = params.toString();
    return text ? `?${text}` : '';
}

export default function Index({
    conversations,
    filters,
    mailboxes,
    selected,
    last_synced_at,
    sync_errors,
    categories,
}: Props) {
    function search(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        const data = Object.fromEntries(
            [...new FormData(event.currentTarget).entries()].filter(([, value]) => value !== ''),
        );
        router.get('/inbox', data, { preserveState: true });
    }

    const suffix = query(filters);

    return (
        <AppLayout title="Inbox">
            <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
                <p className="max-w-3xl text-sm text-slate-600">
                    Replies to every mailbox, checked every two minutes. A reply stops that contact's sequences; an
                    unsubscribe or a bounce also adds them to the suppression list.
                </p>
                <div className="flex items-center gap-3 text-xs text-slate-500">
                    <span>Last checked {formatDate(last_synced_at)}</span>
                    <Link
                        href="/inbox/sync"
                        method="post"
                        as="button"
                        preserveScroll
                        className="rounded-md bg-white px-3 py-1.5 text-sm font-medium text-slate-700 ring-1 ring-slate-300 hover:bg-slate-50"
                    >
                        Check now
                    </Link>
                </div>
            </div>

            {sync_errors.length > 0 && (
                <div className="mb-4 rounded-md bg-amber-50 px-3 py-2 text-sm text-amber-800">
                    {sync_errors.map((item) => (
                        <p key={item.email}>
                            Couldn't read <strong>{item.email}</strong>: {item.error}
                        </p>
                    ))}
                </div>
            )}

            <form onSubmit={search} className="mb-4 flex flex-wrap items-end gap-3">
                <Field label="Search" name="q" defaultValue={filters.q} placeholder="Name, email, school" />
                <Select
                    label="Mailbox"
                    name="mailbox"
                    options={mailboxes.map((mailbox) => ({ value: String(mailbox.id), label: mailbox.email }))}
                    defaultValue={filters.mailbox ? String(filters.mailbox) : null}
                    placeholder="All mailboxes"
                />
                <Select
                    label="Type"
                    name="category"
                    options={categories.map((category) => ({ value: category, label: categoryLabels[category] }))}
                    defaultValue={filters.category}
                    placeholder="Any"
                />
                <label className="flex items-center gap-2 py-2 text-sm text-slate-700">
                    <input type="checkbox" name="unread" value="true" defaultChecked={filters.unread} />
                    Unread only
                </label>
                <button className="rounded-md bg-slate-800 px-4 py-2 text-sm font-medium text-white">Filter</button>
                <Link href="/inbox" className="py-2 text-sm text-slate-600">
                    Clear
                </Link>
            </form>

            <div className="grid grid-cols-1 gap-4 xl:grid-cols-[minmax(20rem,26rem)_1fr]">
                <div>
                    <ul className="divide-y divide-slate-100 overflow-hidden rounded-lg bg-white ring-1 ring-slate-200">
                        {conversations.data.length === 0 && (
                            <li className="px-4 py-10 text-center text-sm text-slate-500">
                                No replies yet. They appear here as soon as someone answers a campaign email.
                            </li>
                        )}
                        {conversations.data.map((conversation) => (
                            <li key={conversation.id}>
                                <Link
                                    href={`/inbox/${conversation.id}${suffix}`}
                                    preserveScroll
                                    className={`block px-4 py-3 hover:bg-slate-50 ${
                                        selected?.id === conversation.id ? 'bg-indigo-50' : ''
                                    }`}
                                >
                                    <div className="flex items-center justify-between gap-2">
                                        <span
                                            className={`truncate text-sm ${
                                                conversation.is_unread
                                                    ? 'font-semibold text-slate-900'
                                                    : 'text-slate-700'
                                            }`}
                                        >
                                            {conversation.is_unread && (
                                                <span className="mr-1.5 inline-block h-2 w-2 rounded-full bg-indigo-600" />
                                            )}
                                            {contactName(conversation.contact)}
                                        </span>
                                        <span className="shrink-0 text-xs text-slate-400">
                                            {formatDate(conversation.last_inbound_at)}
                                        </span>
                                    </div>
                                    {conversation.contact?.company && (
                                        <p className="truncate text-xs text-slate-500">
                                            {conversation.contact.company}
                                        </p>
                                    )}
                                    <div className="mt-1 flex items-center gap-2">
                                        <CategoryBadge category={conversation.category} />
                                        <span className="truncate text-xs text-slate-500">{conversation.subject}</span>
                                    </div>
                                    <p className="mt-1 line-clamp-2 text-xs text-slate-500">{conversation.snippet}</p>
                                    {conversation.mailbox && (
                                        <p className="mt-1 text-[11px] text-slate-400">to {conversation.mailbox}</p>
                                    )}
                                </Link>
                            </li>
                        ))}
                    </ul>
                    <Pagination page={conversations} />
                </div>

                <div>
                    {selected ? (
                        <ConversationPane conversation={selected} categories={categories} />
                    ) : (
                        <div className="rounded-lg bg-white px-6 py-16 text-center text-sm text-slate-500 ring-1 ring-slate-200">
                            Pick a conversation to read it and reply.
                        </div>
                    )}
                </div>
            </div>
        </AppLayout>
    );
}

function ConversationPane({
    conversation,
    categories,
}: {
    conversation: SelectedConversation;
    categories: Category[];
}) {
    const contact = conversation.contact;

    return (
        <div className="rounded-lg bg-white ring-1 ring-slate-200">
            <div className="flex flex-wrap items-start justify-between gap-3 border-b border-slate-100 px-5 py-4">
                <div className="min-w-0">
                    <h2 className="truncate text-lg font-semibold">{conversation.subject || '(no subject)'}</h2>
                    <p className="text-sm text-slate-600">
                        {contact ? (
                            <Link href={`/contacts/${contact.id}`} className="text-indigo-600 hover:underline">
                                {contactName(contact)}
                            </Link>
                        ) : (
                            'Unknown sender'
                        )}
                        {contact?.name && <span className="text-slate-500"> &lt;{contact.email}&gt;</span>}
                        {contact?.job_title && <span className="text-slate-500"> · {contact.job_title}</span>}
                        {contact?.company && <span className="text-slate-500"> · {contact.company}</span>}
                    </p>
                    {conversation.mailbox && (
                        <p className="text-xs text-slate-400">Through {conversation.mailbox.email}</p>
                    )}
                </div>
                <div className="flex items-center gap-2">
                    <CategoryBadge category={conversation.category} />
                    <Link
                        href={`/inbox/${conversation.id}`}
                        method="put"
                        data={{ is_unread: true }}
                        as="button"
                        className="text-xs text-slate-500 hover:text-slate-900"
                    >
                        Mark unread
                    </Link>
                </div>
            </div>

            <ol className="divide-y divide-slate-100">
                {conversation.messages.map((message) => (
                    <MessageItem
                        key={message.id}
                        message={message}
                        categories={categories}
                        canChange={conversation.can_reply}
                    />
                ))}
            </ol>

            {conversation.can_reply && conversation.mailbox ? (
                <Form
                    action={`/inbox/${conversation.id}/replies`}
                    method="post"
                    resetOnSuccess
                    options={{ preserveScroll: true }}
                    className="border-t border-slate-200 p-5"
                >
                    {({ errors, processing }) => (
                        <>
                            <label className="flex flex-col gap-1 text-sm">
                                <span className="font-medium text-slate-700">
                                    Reply from {conversation.mailbox?.email}
                                </span>
                                <textarea
                                    name="body"
                                    rows={7}
                                    className="rounded-md border border-slate-300 px-3 py-2 text-sm"
                                    placeholder="Write your reply. The mailbox's signature is added automatically."
                                />
                                {errors.body && <span className="text-xs text-red-600">{errors.body}</span>}
                            </label>
                            <div className="mt-3 flex items-center gap-3">
                                <button
                                    disabled={processing}
                                    className="rounded-md bg-indigo-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50"
                                >
                                    {processing ? 'Sending…' : 'Send reply'}
                                </button>
                                <span className="text-xs text-slate-500">
                                    Sent in the same thread, so it lands under their email.
                                </span>
                            </div>
                        </>
                    )}
                </Form>
            ) : (
                <p className="border-t border-slate-200 p-5 text-sm text-slate-500">
                    You can read this conversation, but replying needs the inbox reply permission.
                </p>
            )}
        </div>
    );
}

function MessageItem({
    message,
    categories,
    canChange,
}: {
    message: InboxMessage;
    categories: Category[];
    canChange: boolean;
}) {
    const [showQuote, setShowQuote] = useState(false);
    const inbound = message.direction === 'inbound';

    return (
        <li className={`px-5 py-4 ${inbound ? '' : 'bg-slate-50'}`}>
            <div className="mb-2 flex flex-wrap items-center justify-between gap-2 text-xs text-slate-500">
                <span>
                    <span className="font-medium text-slate-800">
                        {inbound ? message.from_name || message.from_email : 'You'}
                    </span>
                    {inbound && message.from_name && <span> &lt;{message.from_email}&gt;</span>}
                    {!inbound && <span> to {message.to_email}</span>}
                    <span> · {formatDate(message.at)}</span>
                    {!inbound && message.status === 'bounced' && (
                        <span className="ml-2 font-medium text-red-600">bounced</span>
                    )}
                </span>
                {inbound &&
                    (canChange ? (
                        <select
                            value={message.category ?? 'reply'}
                            onChange={(event) =>
                                router.put(
                                    `/inbox/messages/${message.id}/category`,
                                    { category: event.target.value },
                                    { preserveScroll: true },
                                )
                            }
                            className="rounded-md border border-slate-300 px-2 py-1 text-xs"
                            title="Change what this email is"
                        >
                            {categories.map((category) => (
                                <option key={category} value={category}>
                                    {categoryLabels[category]}
                                </option>
                            ))}
                        </select>
                    ) : (
                        <CategoryBadge category={message.category} />
                    ))}
            </div>
            {message.subject && <p className="mb-1 text-sm font-medium">{message.subject}</p>}
            <div className="text-sm whitespace-pre-wrap text-slate-800">{showQuote ? message.body : message.fresh}</div>
            {message.has_quote && (
                <button
                    onClick={() => setShowQuote(!showQuote)}
                    className="mt-2 text-xs text-slate-500 hover:text-slate-900"
                >
                    {showQuote ? 'Hide quoted text' : 'Show quoted text'}
                </button>
            )}
        </li>
    );
}
