export const contactStatuses = [
    { value: 'active', label: 'Active' },
    { value: 'unsubscribed', label: 'Unsubscribed' },
    { value: 'bounced', label: 'Bounced' },
    { value: 'do_not_contact', label: 'Do not contact' },
];

export const verificationStatuses = [
    { value: 'unverified', label: 'Unverified' },
    { value: 'valid', label: 'Valid' },
    { value: 'risky', label: 'Risky' },
    { value: 'invalid', label: 'Invalid' },
];

export const lawfulBases = [
    { value: 'legitimate_interest', label: 'Legitimate interest' },
    { value: 'consent', label: 'Consent' },
];

export const subscriberTypes = [
    { value: 'corporate', label: 'Corporate (staff at a school or business)' },
    { value: 'individual', label: 'Individual (personal address, needs consent)' },
];

export const suppressionReasons = [
    { value: 'do_not_contact', label: 'Do not contact' },
    { value: 'unsubscribed', label: 'Unsubscribed' },
    { value: 'bounced', label: 'Bounced' },
    { value: 'complaint', label: 'Spam complaint' },
    { value: 'manual', label: 'Other (manual)' },
];

export function formatDate(value: string | null): string {
    return value ? new Date(value).toLocaleString() : '—';
}
