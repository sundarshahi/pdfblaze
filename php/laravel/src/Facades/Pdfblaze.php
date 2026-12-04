<?php

declare(strict_types=1);

namespace Pdfblaze\Laravel\Facades;

use Pdfblaze\Engine;
use Pdfblaze\Laravel\PdfFactory;
use Pdfblaze\Laravel\PendingMerge;
use Pdfblaze\Laravel\PendingPdf;
use Pdfblaze\Laravel\PendingSign;
use Pdfblaze\Pdf;
use Pdfblaze\Signature;
use Illuminate\Support\Facades\Facade;

/**
 * @method static PendingPdf html(string $html)
 * @method static PendingPdf xhtml(string $xml)
 * @method static PendingPdf view(string $view, array<string, mixed> $data = [], array<string, mixed> $mergeData = [])
 * @method static PendingMerge merge(iterable<Pdf|PendingPdf|string> $pdfs = [])
 * @method static PendingSign sign(Pdf|PendingPdf|string $pdf, Signature $signature)
 * @method static PendingSign signFile(string $path, Signature $signature)
 * @method static PendingSign signFromDisk(string $path, Signature $signature, ?string $disk = null)
 * @method static Engine engine()
 *
 * @see PdfFactory
 */
final class Pdfblaze extends Facade
{
    protected static function getFacadeAccessor(): string
    {
        return 'pdfblaze';
    }
}
