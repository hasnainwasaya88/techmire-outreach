import { Form } from '@inertiajs/react';
import { useState } from 'react';

import type { Mailbox, Preset, Provider, Security } from '../types';
import Field from './Field';

interface Props {
    presets: Preset[];
    mailbox?: Mailbox;
}

const securityOptions: { value: Security; label: string }[] = [
    { value: 'starttls', label: 'STARTTLS' },
    { value: 'ssl', label: 'SSL/TLS' },
    { value: 'none', label: 'None (testing only)' },
];

const inputClass = 'rounded-md border border-slate-300 px-3 py-2 focus:border-indigo-500 focus:outline-none';

function Select({
    label,
    name,
    value,
    onChange,
    options,
    error,
}: {
    label: string;
    name: string;
    value: string;
    onChange: (value: string) => void;
    options: { value: string; label: string }[];
    error?: string;
}) {
    return (
        <label className="flex flex-col gap-1 text-sm">
            <span className="font-medium text-slate-700">{label}</span>
            <select name={name} value={value} onChange={(event) => onChange(event.target.value)} className={inputClass}>
                {options.map((option) => (
                    <option key={option.value} value={option.value}>
                        {option.label}
                    </option>
                ))}
            </select>
            {error && <span className="text-xs text-red-600">{error}</span>}
        </label>
    );
}

function Controlled({
    label,
    name,
    value,
    onChange,
    type = 'text',
    error,
}: {
    label: string;
    name: string;
    value: string | number;
    onChange: (value: string) => void;
    type?: string;
    error?: string;
}) {
    return (
        <label className="flex flex-col gap-1 text-sm">
            <span className="font-medium text-slate-700">{label}</span>
            <input
                name={name}
                type={type}
                value={value}
                onChange={(event) => onChange(event.target.value)}
                className={inputClass}
            />
            {error && <span className="text-xs text-red-600">{error}</span>}
        </label>
    );
}

export default function MailboxForm({ presets, mailbox }: Props) {
    const editing = mailbox !== undefined;
    const initial = presets.find((preset) => preset.provider === (mailbox?.provider ?? 'google')) ?? presets[0];

    const [provider, setProvider] = useState<Provider>(initial.provider);
    const [smtpHost, setSmtpHost] = useState(mailbox?.smtp_host ?? initial.smtp_host);
    const [smtpPort, setSmtpPort] = useState<string | number>(mailbox?.smtp_port ?? initial.smtp_port);
    const [smtpSecurity, setSmtpSecurity] = useState<string>(mailbox?.smtp_security ?? initial.smtp_security);
    const [imapHost, setImapHost] = useState(mailbox?.imap_host ?? initial.imap_host);
    const [imapPort, setImapPort] = useState<string | number>(mailbox?.imap_port ?? initial.imap_port);
    const [imapSecurity, setImapSecurity] = useState<string>(mailbox?.imap_security ?? initial.imap_security);
    const [dailyLimit, setDailyLimit] = useState<string | number>(
        mailbox?.daily_limit ?? initial.recommended_daily_limit,
    );

    const preset = presets.find((candidate) => candidate.provider === provider) ?? initial;

    function choose(next: string) {
        const chosen = presets.find((candidate) => candidate.provider === next);
        if (!chosen) return;
        setProvider(chosen.provider);
        if (chosen.provider !== 'custom') {
            setSmtpHost(chosen.smtp_host);
            setSmtpPort(chosen.smtp_port);
            setSmtpSecurity(chosen.smtp_security);
            setImapHost(chosen.imap_host);
            setImapPort(chosen.imap_port);
            setImapSecurity(chosen.imap_security);
        }
        if (Number(dailyLimit) > chosen.daily_ceiling) setDailyLimit(chosen.daily_ceiling);
    }

    return (
        <Form
            action={editing ? `/mailboxes/${mailbox.id}` : '/mailboxes'}
            method={editing ? 'put' : 'post'}
            className="grid max-w-3xl grid-cols-1 gap-6"
        >
            {({ errors, processing }) => (
                <>
                    <section className="grid grid-cols-1 gap-4 rounded-lg bg-white p-6 ring-1 ring-slate-200 sm:grid-cols-2">
                        <h2 className="font-semibold sm:col-span-2">Sender</h2>
                        {editing ? (
                            <Field label="Email address" name="email_display" defaultValue={mailbox.email} readOnly />
                        ) : (
                            <Field
                                label="Email address"
                                name="email"
                                type="email"
                                error={errors.email}
                                placeholder="hasnain@techmiresolutions.com"
                            />
                        )}
                        <Field
                            label="Display name"
                            name="from_name"
                            defaultValue={mailbox?.from_name}
                            error={errors.from_name}
                            placeholder="Hasnain from Techmire"
                        />
                        <Field
                            label="Reply-to (optional)"
                            name="reply_to"
                            type="email"
                            defaultValue={mailbox?.reply_to}
                            error={errors.reply_to}
                        />
                        <label className="flex flex-col gap-1 text-sm sm:col-span-2">
                            <span className="font-medium text-slate-700">Signature</span>
                            <textarea
                                name="signature"
                                rows={4}
                                defaultValue={mailbox?.signature ?? ''}
                                className={inputClass}
                            />
                            {errors.signature && <span className="text-xs text-red-600">{errors.signature}</span>}
                        </label>
                    </section>

                    <section className="grid grid-cols-1 gap-4 rounded-lg bg-white p-6 ring-1 ring-slate-200 sm:grid-cols-3">
                        <h2 className="font-semibold sm:col-span-3">Connection (app password)</h2>
                        <div className="sm:col-span-3">
                            <Select
                                label="Provider"
                                name="provider"
                                value={provider}
                                onChange={choose}
                                options={presets.map((candidate) => ({
                                    value: candidate.provider,
                                    label: candidate.label,
                                }))}
                                error={errors.provider}
                            />
                            <p className="mt-2 text-xs text-slate-500">{preset.help}</p>
                        </div>
                        <Controlled
                            label="SMTP host"
                            name="smtp_host"
                            value={smtpHost}
                            onChange={setSmtpHost}
                            error={errors.smtp_host}
                        />
                        <Controlled
                            label="SMTP port"
                            name="smtp_port"
                            type="number"
                            value={smtpPort}
                            onChange={setSmtpPort}
                            error={errors.smtp_port}
                        />
                        <Select
                            label="SMTP security"
                            name="smtp_security"
                            value={smtpSecurity}
                            onChange={setSmtpSecurity}
                            options={securityOptions}
                            error={errors.smtp_security}
                        />
                        <Field
                            label="SMTP username"
                            name="smtp_username"
                            defaultValue={mailbox?.smtp_username}
                            hint="Leave blank to use the email address."
                            error={errors.smtp_username}
                        />
                        <Field
                            label="SMTP password"
                            name="smtp_password"
                            type="password"
                            autoComplete="new-password"
                            hint={
                                editing && mailbox.has_smtp_password
                                    ? 'Saved. Leave blank to keep it.'
                                    : 'Your app password.'
                            }
                            error={errors.smtp_password}
                        />
                        <div />
                        <Controlled
                            label="IMAP host"
                            name="imap_host"
                            value={imapHost}
                            onChange={setImapHost}
                            error={errors.imap_host}
                        />
                        <Controlled
                            label="IMAP port"
                            name="imap_port"
                            type="number"
                            value={imapPort}
                            onChange={setImapPort}
                            error={errors.imap_port}
                        />
                        <Select
                            label="IMAP security"
                            name="imap_security"
                            value={imapSecurity}
                            onChange={setImapSecurity}
                            options={securityOptions}
                            error={errors.imap_security}
                        />
                        <Field
                            label="IMAP username"
                            name="imap_username"
                            defaultValue={mailbox?.imap_username}
                            hint="Leave blank to use the email address."
                            error={errors.imap_username}
                        />
                        <Field
                            label="IMAP password"
                            name="imap_password"
                            type="password"
                            autoComplete="new-password"
                            hint={
                                editing && mailbox.has_imap_password
                                    ? 'Saved. Leave blank to keep it.'
                                    : 'Leave blank to use the SMTP password.'
                            }
                            error={errors.imap_password}
                        />
                    </section>

                    <section className="grid grid-cols-1 gap-4 rounded-lg bg-white p-6 ring-1 ring-slate-200 sm:grid-cols-2">
                        <h2 className="font-semibold sm:col-span-2">Sending limits</h2>
                        <div>
                            <Controlled
                                label="Daily limit"
                                name="daily_limit"
                                type="number"
                                value={dailyLimit}
                                onChange={setDailyLimit}
                                error={errors.daily_limit}
                            />
                            <p className="mt-1 text-xs text-slate-500">
                                {preset.label} allows up to {preset.daily_ceiling} a day. Start new mailboxes around{' '}
                                {preset.recommended_daily_limit}.
                            </p>
                        </div>
                        <Field
                            label="Minimum gap between sends (seconds)"
                            name="min_gap_seconds"
                            type="number"
                            min={0}
                            defaultValue={mailbox?.min_gap_seconds ?? 120}
                            error={errors.min_gap_seconds}
                        />
                    </section>

                    <div>
                        <button
                            disabled={processing}
                            className="rounded-md bg-indigo-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50"
                        >
                            {editing ? 'Save changes' : 'Save mailbox'}
                        </button>
                    </div>
                </>
            )}
        </Form>
    );
}
