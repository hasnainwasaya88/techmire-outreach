import { router, useForm } from '@inertiajs/react';
import { useState } from 'react';

import StatusBadge from '../../components/StatusBadge';
import AppLayout from '../../layouts/AppLayout';

interface Campaign {
    id: number;
    name: string;
    description: string | null;
    status: string;
    owner_id: number | null;
    timezone: string;
    working_days: string;
    window_start: string;
    window_end: string;
    starts_on: string | null;
    ends_on: string | null;
    daily_limit: number;
    stop_on_reply: boolean;
    reviewed_at: string | null;
    launch_when_reviewed: boolean;
    include_risky: boolean;
    paused_reason: string | null;
}

interface Step {
    id: number;
    position: number;
    subject: string;
    body: string;
    delay_amount: number;
    delay_unit: 'hours' | 'days' | 'working_days';
    reply_in_thread: boolean;
    warnings: string[];
    preview?: { to: string; from: string; subject: string; body: string; missing: string[] };
}

interface Check {
    label: string;
    ok: boolean;
    detail: string | null;
}

interface Props {
    campaign: Campaign;
    listIds: number[];
    mailboxIds: number[];
    lists: { id: number; name: string; contacts_count: number }[];
    mailboxes: { id: number; email: string; eligible: boolean; daily_limit: number; status: string }[];
    members: { id: number; name: string; email: string }[];
    steps: Step[];
    variables: string[];
    templates: { id: number; name: string; category: string }[];
    checklist: Check[];
    audience: {
        ready: number;
        in_lists: number;
        suppressed_or_invalid: number;
        in_other_campaign: number;
        not_verified_valid: number;
    };
    reviewer: string | null;
    report: {
        enrollments: Record<string, number>;
        messages: Record<string, number>;
        per_day: Record<string, number>;
    };
    problems: {
        id: number;
        to: string;
        step: number;
        status: string;
        reason: string | null;
        attempts: number;
        next_attempt_at: string | null;
    }[];
    recent: {
        id: number;
        to: string;
        step: number;
        status: string;
        subject: string;
        due_at: string;
        sent_at: string;
    }[];
    enrollments: {
        id: number;
        email: string;
        status: string;
        current_step: number;
        next_send_at: string | null;
        ended_reason: string | null;
    }[];
    can: {
        update: boolean;
        launch: boolean;
        review: boolean;
        delete: boolean;
        auto_launch: boolean;
        include_risky: boolean;
    };
}

const DAYS = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
const panel = 'rounded-lg bg-white p-5 ring-1 ring-slate-200';
const input = 'rounded-md border border-slate-300 px-3 py-2 text-sm focus:border-indigo-500 focus:outline-none';
const button = 'rounded-md px-4 py-2 text-sm font-medium disabled:opacity-50';

function when(value: string | null) {
    return value ? new Date(value).toLocaleString('en-GB', { dateStyle: 'medium', timeStyle: 'short' }) : '—';
}

export default function Show(props: Props) {
    const { campaign, checklist, can } = props;
    const editable = can.update && (campaign.status === 'draft' || campaign.status === 'paused');
    const ready = checklist.every((check) => check.ok);

    function confirmThen(message: string, action: () => void) {
        if (confirm(message)) action();
    }

    return (
        <AppLayout title={campaign.name}>
            <div className="mb-6 flex flex-wrap items-center gap-3">
                <StatusBadge status={campaign.status} />
                {campaign.reviewed_at ? (
                    <span className="text-sm text-slate-600">
                        Reviewed by {props.reviewer} on {when(campaign.reviewed_at)}
                    </span>
                ) : (
                    <span className="text-sm text-amber-700">Not reviewed yet</span>
                )}
                {campaign.launch_when_reviewed && campaign.status === 'draft' && (
                    <span className="rounded-full bg-indigo-50 px-2 py-0.5 text-xs text-indigo-700">
                        Launches when reviewed
                    </span>
                )}
                {campaign.paused_reason && campaign.status === 'paused' && (
                    <span className="text-sm text-slate-500">{campaign.paused_reason}</span>
                )}
                <div className="ml-auto flex flex-wrap gap-2">
                    {can.review &&
                        (campaign.reviewed_at ? (
                            <button
                                className={`${button} bg-white ring-1 ring-slate-300`}
                                onClick={() => router.delete(`/campaigns/${campaign.id}/review`)}
                            >
                                Withdraw review
                            </button>
                        ) : (
                            <button
                                className={`${button} bg-white text-indigo-700 ring-1 ring-indigo-300`}
                                onClick={() =>
                                    confirmThen(
                                        campaign.launch_when_reviewed && campaign.status === 'draft'
                                            ? 'Have you read every email in the preview, checked the lists and mailbox, and are happy for it to send? Marking it reviewed launches it straight away.'
                                            : 'Have you read every email in the preview, checked the lists and mailbox, and are happy for it to send?',
                                        () => router.post(`/campaigns/${campaign.id}/review`),
                                    )
                                }
                            >
                                Mark as reviewed
                            </button>
                        ))}
                    {can.auto_launch && campaign.status === 'draft' && (
                        <button
                            className={`${button} bg-white ring-1 ring-slate-300`}
                            onClick={() =>
                                campaign.launch_when_reviewed
                                    ? router.delete(`/campaigns/${campaign.id}/auto-launch`)
                                    : router.post(`/campaigns/${campaign.id}/auto-launch`)
                            }
                        >
                            {campaign.launch_when_reviewed ? "Don't launch on review" : 'Launch when reviewed'}
                        </button>
                    )}
                    {can.launch && (campaign.status === 'draft' || campaign.status === 'paused') && (
                        <button
                            disabled={!ready}
                            title={ready ? '' : 'Finish the checklist first'}
                            className={`${button} bg-indigo-600 text-white`}
                            onClick={() =>
                                confirmThen(
                                    campaign.status === 'draft'
                                        ? `Launch and enroll ${props.audience.ready} contacts?`
                                        : 'Resume sending?',
                                    () => router.post(`/campaigns/${campaign.id}/launch`),
                                )
                            }
                        >
                            {campaign.status === 'draft' ? 'Launch' : 'Resume'}
                        </button>
                    )}
                    {can.launch && campaign.status === 'active' && (
                        <button
                            className={`${button} bg-amber-500 text-white`}
                            onClick={() => router.put(`/campaigns/${campaign.id}/launch`)}
                        >
                            Pause
                        </button>
                    )}
                    {can.launch && (campaign.status === 'active' || campaign.status === 'paused') && (
                        <button
                            className={`${button} bg-red-600 text-white`}
                            onClick={() =>
                                confirmThen('Stop this campaign for good? Unsent emails are cancelled.', () =>
                                    router.delete(`/campaigns/${campaign.id}/launch`),
                                )
                            }
                        >
                            Stop
                        </button>
                    )}
                    {can.delete && campaign.status === 'draft' && (
                        <button
                            className={`${button} text-red-600`}
                            onClick={() =>
                                confirmThen('Delete this draft campaign?', () =>
                                    router.delete(`/campaigns/${campaign.id}`),
                                )
                            }
                        >
                            Delete
                        </button>
                    )}
                </div>
            </div>

            <div className="grid gap-6 lg:grid-cols-3">
                <section className={`${panel} lg:col-span-1`}>
                    <h2 className="mb-3 font-semibold">Before launch</h2>
                    <ul className="space-y-2 text-sm">
                        {checklist.map((check) => (
                            <li key={check.label} className="flex gap-2">
                                <span className={check.ok ? 'text-green-600' : 'text-red-600'}>
                                    {check.ok ? '✓' : '✗'}
                                </span>
                                <span>
                                    {check.label}
                                    {check.detail && (
                                        <span className="block text-xs text-slate-500">{check.detail}</span>
                                    )}
                                </span>
                            </li>
                        ))}
                    </ul>
                    <div className="mt-4 rounded-md bg-slate-50 p-3 text-xs text-slate-600">
                        {props.audience.in_lists} contacts in the chosen lists: <strong>{props.audience.ready}</strong>{' '}
                        ready to enroll, {props.audience.suppressed_or_invalid} suppressed or invalid,{' '}
                        {props.audience.in_other_campaign} already in another live campaign,{' '}
                        <strong>{props.audience.not_verified_valid}</strong> not verified valid (left out).
                    </div>
                    <div className="mt-3 text-xs text-slate-600">
                        {campaign.include_risky
                            ? 'Emails valid and risky (catch-all) addresses.'
                            : 'Emails only addresses whose email check is valid. Risky, unverified and invalid ones are left out, and their queued emails are cancelled.'}
                        {can.include_risky && (
                            <button
                                className="mt-2 block rounded-md bg-white px-2 py-1 font-medium ring-1 ring-slate-300"
                                onClick={() =>
                                    confirmThen(
                                        campaign.include_risky
                                            ? 'Email valid addresses only from now on?'
                                            : 'Also email risky (catch-all) addresses? Their servers accept everything, so some of these emails will bounce later or never reach a person.',
                                        () =>
                                            campaign.include_risky
                                                ? router.delete(`/campaigns/${campaign.id}/risky-addresses`, {
                                                      preserveScroll: true,
                                                  })
                                                : router.post(
                                                      `/campaigns/${campaign.id}/risky-addresses`,
                                                      {},
                                                      { preserveScroll: true },
                                                  ),
                                    )
                                }
                            >
                                {campaign.include_risky
                                    ? 'Valid addresses only'
                                    : 'Also send to risky (catch-all) addresses'}
                            </button>
                        )}
                    </div>
                </section>
                <div className="lg:col-span-2">
                    <Settings {...props} editable={editable} />
                </div>
            </div>

            <Sequence {...props} editable={editable} />
            <Report {...props} />
            <Contacts {...props} />
        </AppLayout>
    );
}

function Settings({
    campaign,
    listIds,
    mailboxIds,
    lists,
    mailboxes,
    members,
    editable,
}: Props & { editable: boolean }) {
    const form = useForm({
        name: campaign.name,
        description: campaign.description ?? '',
        owner_id: campaign.owner_id,
        list_ids: listIds,
        mailbox_ids: mailboxIds,
        timezone: campaign.timezone,
        working_days: campaign.working_days.split(',').map(Number),
        window_start: campaign.window_start,
        window_end: campaign.window_end,
        starts_on: campaign.starts_on ?? '',
        ends_on: campaign.ends_on ?? '',
        daily_limit: campaign.daily_limit,
        stop_on_reply: campaign.stop_on_reply,
    });

    function toggle(key: 'list_ids' | 'mailbox_ids' | 'working_days', id: number) {
        const current = form.data[key];
        form.setData(key, current.includes(id) ? current.filter((value) => value !== id) : [...current, id]);
    }

    const error = (key: string) =>
        (form.errors as Record<string, string>)[key] && (
            <span className="text-xs text-red-600">{(form.errors as Record<string, string>)[key]}</span>
        );

    return (
        <form
            className={panel}
            onSubmit={(event) => {
                event.preventDefault();
                form.put(`/campaigns/${campaign.id}`, { preserveScroll: true });
            }}
        >
            <fieldset disabled={!editable} className="grid gap-4 sm:grid-cols-2">
                <h2 className="font-semibold sm:col-span-2">Settings {!editable && '(pause to edit)'}</h2>
                <label className="flex flex-col gap-1 text-sm">
                    <span className="font-medium">Name</span>
                    <input
                        className={input}
                        value={form.data.name}
                        onChange={(e) => form.setData('name', e.target.value)}
                    />
                    {error('name')}
                </label>
                <label className="flex flex-col gap-1 text-sm">
                    <span className="font-medium">Owner (reviews before launch)</span>
                    <select
                        className={input}
                        value={form.data.owner_id ?? ''}
                        onChange={(e) => form.setData('owner_id', e.target.value ? Number(e.target.value) : null)}
                    >
                        <option value="">Nobody</option>
                        {members.map((member) => (
                            <option key={member.id} value={member.id}>
                                {member.name}
                            </option>
                        ))}
                    </select>
                    {error('owner_id')}
                </label>
                <div className="text-sm">
                    <p className="mb-1 font-medium">Lists</p>
                    <div className="max-h-40 space-y-1 overflow-y-auto rounded-md border border-slate-200 p-2">
                        {lists.map((list) => (
                            <label key={list.id} className="flex items-center gap-2">
                                <input
                                    type="checkbox"
                                    checked={form.data.list_ids.includes(list.id)}
                                    onChange={() => toggle('list_ids', list.id)}
                                />
                                {list.name} <span className="text-slate-400">({list.contacts_count})</span>
                            </label>
                        ))}
                    </div>
                </div>
                <div className="text-sm">
                    <p className="mb-1 font-medium">Send from</p>
                    <div className="max-h-40 space-y-1 overflow-y-auto rounded-md border border-slate-200 p-2">
                        {mailboxes.map((mailbox) => (
                            <label key={mailbox.id} className="flex items-center gap-2">
                                <input
                                    type="checkbox"
                                    checked={form.data.mailbox_ids.includes(mailbox.id)}
                                    onChange={() => toggle('mailbox_ids', mailbox.id)}
                                />
                                {mailbox.email}
                                {!mailbox.eligible && <StatusBadge status={mailbox.status} />}
                            </label>
                        ))}
                    </div>
                </div>
                <div className="text-sm sm:col-span-2">
                    <p className="mb-1 font-medium">Working days and hours ({form.data.timezone})</p>
                    <div className="flex flex-wrap items-center gap-3">
                        {DAYS.map((day, index) => (
                            <label key={day} className="flex items-center gap-1">
                                <input
                                    type="checkbox"
                                    checked={form.data.working_days.includes(index + 1)}
                                    onChange={() => toggle('working_days', index + 1)}
                                />
                                {day}
                            </label>
                        ))}
                        <input
                            type="time"
                            className={input}
                            value={form.data.window_start}
                            onChange={(e) => form.setData('window_start', e.target.value)}
                        />
                        to
                        <input
                            type="time"
                            className={input}
                            value={form.data.window_end}
                            onChange={(e) => form.setData('window_end', e.target.value)}
                        />
                    </div>
                    {error('window_start')}
                    {error('window_end')}
                </div>
                <label className="flex flex-col gap-1 text-sm">
                    <span className="font-medium">Start date (optional)</span>
                    <input
                        type="date"
                        className={input}
                        value={form.data.starts_on}
                        onChange={(e) => form.setData('starts_on', e.target.value)}
                    />
                    {error('starts_on')}
                </label>
                <label className="flex flex-col gap-1 text-sm">
                    <span className="font-medium">End date (optional)</span>
                    <input
                        type="date"
                        className={input}
                        value={form.data.ends_on}
                        onChange={(e) => form.setData('ends_on', e.target.value)}
                    />
                    {error('ends_on')}
                </label>
                <label className="flex flex-col gap-1 text-sm">
                    <span className="font-medium">Most emails a day (this campaign)</span>
                    <input
                        type="number"
                        min={1}
                        className={input}
                        value={form.data.daily_limit}
                        onChange={(e) => form.setData('daily_limit', Number(e.target.value))}
                    />
                    <span className="text-xs text-slate-500">Each mailbox's own daily limit also applies.</span>
                    {error('daily_limit')}
                </label>
                <label className="flex items-center gap-2 self-center text-sm">
                    <input
                        type="checkbox"
                        checked={form.data.stop_on_reply}
                        onChange={(e) => form.setData('stop_on_reply', e.target.checked)}
                    />
                    Stop a contact's sequence when they reply
                </label>
                {editable && (
                    <div className="sm:col-span-2">
                        <button disabled={form.processing} className={`${button} bg-indigo-600 text-white`}>
                            Save settings
                        </button>
                    </div>
                )}
            </fieldset>
        </form>
    );
}

function Sequence({ campaign, steps, variables, templates, editable }: Props & { editable: boolean }) {
    const [templateId, setTemplateId] = useState('');

    return (
        <section className={`${panel} mt-6`}>
            <div className="mb-4 flex flex-wrap items-center gap-3">
                <h2 className="font-semibold">Emails</h2>
                <p className="text-xs text-slate-500">
                    Variables: {variables.map((name) => `{{${name}}}`).join(' ')}. Add a fallback with{' '}
                    <code>{'{{first_name|there}}'}</code>. Without one, a contact missing that field is held for review.
                    Every email gets the company name and an unsubscribe link in its footer automatically.
                </p>
            </div>
            <div className="space-y-6">
                {steps.map((step) => (
                    <StepEditor key={step.id} step={step} editable={editable} />
                ))}
            </div>
            {editable && (
                <div className="mt-4 flex items-center gap-2">
                    <select className={input} value={templateId} onChange={(e) => setTemplateId(e.target.value)}>
                        <option value="">Blank email</option>
                        {templates
                            .filter((template) => template.category !== 'reply')
                            .map((template) => (
                                <option key={template.id} value={template.id}>
                                    From template: {template.name}
                                </option>
                            ))}
                    </select>
                    <button
                        className={`${button} bg-white text-indigo-700 ring-1 ring-indigo-300`}
                        onClick={() =>
                            router.post(
                                `/campaigns/${campaign.id}/steps`,
                                { template_id: templateId ? Number(templateId) : null },
                                { preserveScroll: true },
                            )
                        }
                    >
                        Add email {steps.length + 1}
                    </button>
                </div>
            )}
        </section>
    );
}

function StepEditor({ step, editable }: { step: Step; editable: boolean }) {
    const form = useForm({
        subject: step.subject,
        body: step.body,
        delay_amount: step.delay_amount,
        delay_unit: step.delay_unit,
        reply_in_thread: step.reply_in_thread,
    });
    const threaded = step.position > 1 && form.data.reply_in_thread;

    return (
        <div className="grid gap-4 border-t border-slate-100 pt-4 lg:grid-cols-2">
            <form
                onSubmit={(event) => {
                    event.preventDefault();
                    form.put(`/steps/${step.id}`, { preserveScroll: true });
                }}
            >
                <fieldset disabled={!editable} className="flex flex-col gap-3 text-sm">
                    <div className="flex flex-wrap items-center gap-2">
                        <span className="font-semibold">Email {step.position}</span>
                        {step.position === 1 ? (
                            <span className="text-slate-500">sent first</span>
                        ) : (
                            <>
                                <span className="text-slate-500">sent</span>
                                <input
                                    type="number"
                                    min={0}
                                    className={`${input} w-20`}
                                    value={form.data.delay_amount}
                                    onChange={(e) => form.setData('delay_amount', Number(e.target.value))}
                                />
                                <select
                                    className={input}
                                    value={form.data.delay_unit}
                                    onChange={(e) =>
                                        form.setData('delay_unit', e.target.value as 'hours' | 'days' | 'working_days')
                                    }
                                >
                                    <option value="working_days">working days</option>
                                    <option value="days">days</option>
                                    <option value="hours">hours</option>
                                </select>
                                <span className="text-slate-500">after the previous one (next working time)</span>
                                <label className="flex items-center gap-1">
                                    <input
                                        type="checkbox"
                                        checked={form.data.reply_in_thread}
                                        onChange={(e) => form.setData('reply_in_thread', e.target.checked)}
                                    />
                                    reply in the same thread
                                </label>
                            </>
                        )}
                    </div>
                    {!threaded && (
                        <input
                            className={input}
                            placeholder="Subject"
                            value={form.data.subject}
                            onChange={(e) => form.setData('subject', e.target.value)}
                        />
                    )}
                    {form.errors.subject && <span className="text-xs text-red-600">{form.errors.subject}</span>}
                    <textarea
                        rows={10}
                        className={`${input} font-mono`}
                        value={form.data.body}
                        onChange={(e) => form.setData('body', e.target.value)}
                    />
                    {form.errors.body && <span className="text-xs text-red-600">{form.errors.body}</span>}
                    {step.warnings.length > 0 && (
                        <ul className="list-disc rounded-md bg-amber-50 py-2 pr-2 pl-6 text-xs text-amber-800">
                            {step.warnings.map((warning) => (
                                <li key={warning}>{warning}</li>
                            ))}
                        </ul>
                    )}
                    {editable && (
                        <div className="flex gap-2">
                            <button disabled={form.processing} className={`${button} bg-indigo-600 text-white`}>
                                Save email {step.position}
                            </button>
                            <button
                                type="button"
                                className={`${button} text-red-600`}
                                onClick={() =>
                                    confirm(`Remove email ${step.position}?`) &&
                                    router.delete(`/steps/${step.id}`, { preserveScroll: true })
                                }
                            >
                                Remove
                            </button>
                        </div>
                    )}
                </fieldset>
            </form>
            <div className="rounded-md bg-slate-50 p-4 text-sm ring-1 ring-slate-200">
                <p className="mb-2 text-xs font-medium text-slate-500 uppercase">Preview (saved version)</p>
                {step.preview ? (
                    <>
                        <p className="text-xs text-slate-500">
                            From {step.preview.from} to {step.preview.to}
                        </p>
                        <p className="my-2 font-semibold">
                            {threaded ? 'Re: (the first email’s subject)' : step.preview.subject}
                        </p>
                        <pre className="font-sans whitespace-pre-wrap">{step.preview.body}</pre>
                        {step.preview.missing.length > 0 && (
                            <p className="mt-2 text-xs text-amber-700">
                                This contact would be held: no value for {step.preview.missing.join(', ')}.
                            </p>
                        )}
                    </>
                ) : (
                    <p className="text-slate-500">Pick a list and a mailbox to preview with a real contact.</p>
                )}
            </div>
        </div>
    );
}

function Report({ report, problems, recent }: Props) {
    const days = Object.entries(report.per_day);
    const most = Math.max(1, ...days.map(([, count]) => count));
    const tiles: [string, number][] = [
        ['Sent', report.messages.sent ?? 0],
        ['Waiting to send', (report.messages.scheduled ?? 0) + (report.messages.sending ?? 0)],
        ['Held for review', report.messages.held ?? 0],
        ['Retrying', report.messages.retrying ?? 0],
        ['Failed', report.messages.failed ?? 0],
        ['Bounced', report.messages.bounced ?? 0],
        ['Replied', report.enrollments.replied ?? 0],
        ['Unsubscribed', report.enrollments.unsubscribed ?? 0],
        ['Finished sequence', report.enrollments.completed ?? 0],
    ];

    return (
        <section className={`${panel} mt-6`}>
            <h2 className="mb-4 font-semibold">Report</h2>
            <div className="mb-6 grid grid-cols-3 gap-3 sm:grid-cols-5 lg:grid-cols-9">
                {tiles.map(([label, value]) => (
                    <div key={label} className="rounded-md bg-slate-50 p-3">
                        <p className="text-xs text-slate-500">{label}</p>
                        <p className="text-xl font-semibold">{value}</p>
                    </div>
                ))}
            </div>
            <p className="mb-2 text-sm font-medium">Sent per day (last 14 days)</p>
            {days.length === 0 ? (
                <p className="mb-6 text-sm text-slate-500">Nothing sent yet.</p>
            ) : (
                <div className="mb-6 flex h-32 items-end gap-2">
                    {days.map(([day, count]) => (
                        <div key={day} className="flex flex-1 flex-col items-center gap-1" title={`${day}: ${count}`}>
                            <span className="text-xs">{count}</span>
                            <div
                                className="w-full rounded-t bg-indigo-500"
                                style={{ height: `${(count / most) * 90}px` }}
                            />
                            <span className="text-[10px] text-slate-500">{day.slice(5)}</span>
                        </div>
                    ))}
                </div>
            )}
            {problems.length > 0 && (
                <>
                    <p className="mb-2 text-sm font-medium">Needs attention (held, retrying, failed, bounced)</p>
                    <table className="mb-6 w-full text-left text-sm">
                        <tbody>
                            {problems.map((problem) => (
                                <tr key={problem.id} className="border-t border-slate-100">
                                    <td className="py-1 pr-3">{problem.to}</td>
                                    <td className="py-1 pr-3">Email {problem.step}</td>
                                    <td className="py-1 pr-3">
                                        <StatusBadge status={problem.status} />
                                    </td>
                                    <td className="py-1 text-slate-600">
                                        {problem.reason}
                                        {problem.next_attempt_at && ` — next try ${when(problem.next_attempt_at)}`}
                                    </td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </>
            )}
            <p className="mb-2 text-sm font-medium">Latest emails</p>
            <table className="w-full text-left text-sm">
                <tbody>
                    {recent.map((message) => (
                        <tr key={message.id} className="border-t border-slate-100">
                            <td className="py-1 pr-3">{message.to}</td>
                            <td className="py-1 pr-3">Email {message.step}</td>
                            <td className="py-1 pr-3">{message.subject}</td>
                            <td className="py-1 pr-3">
                                <StatusBadge status={message.status} />
                            </td>
                            <td className="py-1 text-slate-500">{when(message.sent_at ?? message.due_at)}</td>
                        </tr>
                    ))}
                    {recent.length === 0 && (
                        <tr>
                            <td className="py-2 text-slate-500">None yet.</td>
                        </tr>
                    )}
                </tbody>
            </table>
        </section>
    );
}

function Contacts({ enrollments, can }: Props) {
    if (enrollments.length === 0) return null;

    const act = (id: number, action: string) => router.put(`/enrollments/${id}`, { action }, { preserveScroll: true });

    return (
        <section className={`${panel} mt-6`}>
            <h2 className="mb-3 font-semibold">Contacts in this campaign (first 200)</h2>
            <table className="w-full text-left text-sm">
                <thead className="text-xs text-slate-500 uppercase">
                    <tr>
                        <th className="py-1">Contact</th>
                        <th className="py-1">Status</th>
                        <th className="py-1">Emails sent</th>
                        <th className="py-1">Next email</th>
                        <th />
                    </tr>
                </thead>
                <tbody>
                    {enrollments.map((enrollment) => (
                        <tr key={enrollment.id} className="border-t border-slate-100">
                            <td className="py-1">{enrollment.email}</td>
                            <td className="py-1" title={enrollment.ended_reason ?? ''}>
                                <StatusBadge status={enrollment.status} />
                            </td>
                            <td className="py-1">{enrollment.current_step}</td>
                            <td className="py-1 text-slate-500">{when(enrollment.next_send_at)}</td>
                            <td className="py-1 text-right">
                                {can.launch && enrollment.status === 'active' && (
                                    <button className="mr-3 text-amber-700" onClick={() => act(enrollment.id, 'pause')}>
                                        Pause
                                    </button>
                                )}
                                {can.launch && enrollment.status === 'paused' && (
                                    <button
                                        className="mr-3 text-indigo-700"
                                        onClick={() => act(enrollment.id, 'resume')}
                                    >
                                        Resume
                                    </button>
                                )}
                                {can.launch && (enrollment.status === 'active' || enrollment.status === 'paused') && (
                                    <button className="text-red-600" onClick={() => act(enrollment.id, 'remove')}>
                                        Remove
                                    </button>
                                )}
                            </td>
                        </tr>
                    ))}
                </tbody>
            </table>
        </section>
    );
}
