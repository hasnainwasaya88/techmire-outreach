import { router, useForm } from '@inertiajs/react';

import AppLayout from '../../layouts/AppLayout';

type Category = 'first_email' | 'follow_up' | 'reply';

const CATEGORIES: Record<Category, string> = {
    first_email: 'Email 1',
    follow_up: 'Follow-up',
    reply: 'Reply (for the inbox)',
};

interface Template {
    id: number;
    name: string;
    category: Category;
    notes: string | null;
    subject: string;
    body: string;
    warnings: string[];
}

const input = 'rounded-md border border-slate-300 px-3 py-2 text-sm focus:border-indigo-500 focus:outline-none';

export default function Index({
    templates,
    variables,
    canCreate,
}: {
    templates: Template[];
    variables: string[];
    canCreate: boolean;
}) {
    return (
        <AppLayout title="Templates">
            <p className="mb-4 text-sm text-slate-600">
                Reusable emails for campaign steps. Variables: {variables.map((name) => `{{${name}}}`).join(' ')}. Write{' '}
                <code>{'{{first_name|there}}'}</code> to fall back when a contact has no value.
            </p>
            <div className="space-y-4">
                {canCreate && <Editor />}
                {templates.map((template) => (
                    <Editor key={template.id} template={template} />
                ))}
            </div>
        </AppLayout>
    );
}

function Editor({ template }: { template?: Template }) {
    const form = useForm({
        name: template?.name ?? '',
        category: template?.category ?? ('first_email' as Category),
        notes: template?.notes ?? '',
        subject: template?.subject ?? '',
        body: template?.body ?? 'Hi {{first_name|there}},\n\n\n\nBest wishes,\n{{sender_name}}',
    });

    return (
        <form
            className="grid gap-3 rounded-lg bg-white p-4 ring-1 ring-slate-200"
            onSubmit={(event) => {
                event.preventDefault();
                if (template) {
                    form.put(`/templates/${template.id}`, { preserveScroll: true });
                } else {
                    form.post('/templates', { preserveScroll: true, onSuccess: () => form.reset() });
                }
            }}
        >
            <div className="flex flex-wrap items-center gap-2">
                <p className="text-sm font-semibold">{template ? template.name : 'New template'}</p>
                <select
                    className={input}
                    value={form.data.category}
                    onChange={(e) => form.setData('category', e.target.value as Category)}
                >
                    {Object.entries(CATEGORIES).map(([value, label]) => (
                        <option key={value} value={value}>
                            {label}
                        </option>
                    ))}
                </select>
            </div>
            {template?.notes && (
                <p className="rounded-md bg-indigo-50 px-3 py-2 text-xs text-indigo-800">Note: {template.notes}</p>
            )}
            <input
                className={input}
                placeholder="Template name"
                value={form.data.name}
                onChange={(e) => form.setData('name', e.target.value)}
            />
            {form.errors.name && <span className="text-xs text-red-600">{form.errors.name}</span>}
            <input
                className={input}
                placeholder="Notes for whoever uses this template (never sent)"
                value={form.data.notes}
                onChange={(e) => form.setData('notes', e.target.value)}
            />
            <input
                className={input}
                placeholder={form.data.category === 'first_email' ? 'Subject' : 'Subject (not needed: sent as a reply)'}
                value={form.data.subject}
                onChange={(e) => form.setData('subject', e.target.value)}
            />
            <textarea
                rows={8}
                className={`${input} font-mono`}
                value={form.data.body}
                onChange={(e) => form.setData('body', e.target.value)}
            />
            {form.errors.body && <span className="text-xs text-red-600">{form.errors.body}</span>}
            {template && template.warnings.length > 0 && (
                <ul className="list-disc rounded-md bg-amber-50 py-2 pr-2 pl-6 text-xs text-amber-800">
                    {template.warnings.map((warning) => (
                        <li key={warning}>{warning}</li>
                    ))}
                </ul>
            )}
            <div className="flex gap-2">
                <button
                    disabled={form.processing}
                    className="rounded-md bg-indigo-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50"
                >
                    {template ? 'Save' : 'Create template'}
                </button>
                {template && (
                    <button
                        type="button"
                        className="px-4 py-2 text-sm text-red-600"
                        onClick={() => confirm('Delete this template?') && router.delete(`/templates/${template.id}`)}
                    >
                        Delete
                    </button>
                )}
            </div>
        </form>
    );
}
