/* Renders a paragraph with the C library and writes the PDF to the file of its argument (the
 * test `works_from_c` builds and runs it). */
#include <stdio.h>
#include <string.h>

#include "pdfblaze.h"

int main(int argc, char **argv) {
    if (argc != 2 || pdfblaze_abi() != 0 || pdfblaze_protocol() != 1) {
        return 2;
    }
    char *error = NULL;
    PdfblazeEngine *engine = pdfblaze_engine_new(NULL, 0, &error);
    if (engine == NULL) {
        fprintf(stderr, "%s\n", error);
        pdfblaze_string_free(error);
        return 1;
    }
    const char *html = "<p>Hallo aus C</p>";
    char request[128];
    snprintf(request, sizeof request, "{\"id\":1,\"html\":0,\"blobs\":[%zu]}", strlen(html));
    PdfblazeResult *result = pdfblaze_render(engine, request, strlen(request), html, strlen(html));
    size_t length = 0;
    const char *header = pdfblaze_result_header(result, &length);
    if (!pdfblaze_result_ok(result)) {
        fprintf(stderr, "%s\n", header);
        pdfblaze_result_free(result);
        pdfblaze_engine_free(engine);
        return 1;
    }
    const uint8_t *pdf = pdfblaze_result_pdf(result, &length);
    FILE *file = fopen(argv[1], "wb");
    if (file == NULL || fwrite(pdf, 1, length, file) != length || fclose(file) != 0) {
        return 1;
    }
    printf("%s\n", strstr(header, "\"pages\":1") ? "1 page" : header);
    pdfblaze_result_free(result);
    pdfblaze_engine_free(engine);
    return 0;
}
